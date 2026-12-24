//! Small tables are compared with an oracle that evaluates every law of a wide
//! box on every row by definition. A law outside the box is still checked on
//! every row and against every law inside it.
extern crate std;
use super::*;
use std::{vec, vec::Vec};

/// Agreement by definition, without the bounds used by the module.
fn agrees(law: &Law, row: &Row) -> bool {
    let f = law.family;
    let used = f.inputs as usize;
    let (n, d) = f.step;
    let sum: i128 = (0..used)
        .map(|j| n * law.multiples[j] * row.inputs[j])
        .sum();
    if let Rounding::Everywhere = f.rounding {
        // The attainable exact sums form an interval around the plain sum.
        let slack: i128 = (0..used).map(|j| n * law.multiples[j].abs()).sum();
        let sum = [2 * sum - slack, 2 * sum + slack];
        let constant = 2 * d * law.constant;
        let y = [2 * row.output - 1, 2 * row.output + 1];
        let (low, high) = if f.divided {
            let w = row.inputs[used];
            let corners = y.map(|y| [2 * w - 1, 2 * w + 1].map(|w| y * w));
            let all = [corners[0][0], corners[0][1], corners[1][0], corners[1][1]];
            (*all.iter().min().unwrap(), *all.iter().max().unwrap())
        } else {
            (2 * y[0], 2 * y[1])
        };
        // Everything is in quarter units times d.
        return 2 * (sum[0] + constant) <= d * high && 2 * (sum[1] + constant) >= d * low;
    }
    let (mut top, mut bottom) = (sum, d);
    if f.divided {
        bottom *= row.inputs[used];
    }
    if bottom < 0 {
        (top, bottom) = (-top, -bottom);
    }
    top += law.constant * bottom;
    let y = row.output;
    match f.rounding {
        Rounding::Nearest => (2 * top - 2 * y * bottom).abs() <= bottom,
        Rounding::Down => y == top.div_euclid(bottom),
        Rounding::Up => -y == (-top).div_euclid(bottom),
        Rounding::TowardZero => y == top / bottom,
        Rounding::Everywhere => unreachable!(),
    }
}

/// Rank of the columns that the unknowns multiply. Below their number, a
/// whole multiple of some integer vector can be added to any law.
fn rank(family: Family, rows: &[Row]) -> usize {
    let used = family.inputs as usize;
    let mut lines: Vec<Vec<i128>> = rows
        .iter()
        .map(|row| {
            let mut line = row.inputs[..used].to_vec();
            if family.constant {
                line.push(if family.divided { row.inputs[used] } else { 1 });
            }
            line
        })
        .collect();
    let mut rank = 0;
    for column in 0..family.unknowns() {
        let Some(pivot) = (rank..lines.len()).find(|&i| lines[i][column] != 0) else {
            continue;
        };
        lines.swap(rank, pivot);
        let head = lines[rank].clone();
        for line in &mut lines[rank + 1..] {
            let factor = line[column];
            for (value, h) in line.iter_mut().zip(&head) {
                *value = *value * head[column] - h * factor;
            }
        }
        rank += 1;
    }
    rank
}

#[derive(Debug, Default)]
struct Tally([usize; 7]);

fn judge(family: Family, rows: &[Row], reach: i128, tally: &mut Tally) {
    let n = rows.len();
    let zero = |used: bool| if used { reach } else { 0 };
    let k = family.inputs;
    let mut laws: Vec<(usize, Law)> = Vec::new();
    for a in -reach..=reach {
        for b in -zero(k > 1)..=zero(k > 1) {
            for c in -zero(k > 2)..=zero(k > 2) {
                for constant in -zero(family.constant)..=zero(family.constant) {
                    let law = Law {
                        family,
                        multiples: [a, b, c],
                        constant,
                    };
                    let count = rows.iter().filter(|row| agrees(&law, row)).count();
                    laws.push((count, law));
                }
            }
        }
    }
    let most = laws.iter().map(|law| law.0).max().unwrap();
    let leaders = laws.iter().filter(|law| law.0 == most).count();
    let mut scratch = vec![0; 2 * n];
    for budget in 0..n - family.unknowns() {
        let result = infer(family, rows, budget, &mut scratch);
        let Ok(Inference { outcome, evidence }) = result else {
            assert_eq!(result.err(), Some(Refusal::Unidentifiable));
            // Laws beyond the box tie as well when the inputs are dependent.
            assert!(leaders > 1 || rank(family, rows) < family.unknowns());
            tally.0[6] += 1;
            continue;
        };
        assert_eq!(evidence.unresolved, 0);
        let check = |law: &Law, agreement: usize| {
            let named: Vec<_> = law.exceptions(rows).map(Result::unwrap).collect();
            let truth: Vec<_> = (0..n).filter(|&i| !agrees(law, &rows[i])).collect();
            assert_eq!(named, truth);
            assert_eq!(n - named.len(), agreement);
            assert!(named.len() <= budget);
        };
        let rival = |law: &Law| {
            let others = laws.iter().filter(|(_, other)| other != law);
            others.map(|law| law.0).max().unwrap()
        };
        let slot = match outcome {
            Outcome::Unique(fit) => {
                check(&fit.law, fit.agreement);
                assert_eq!(fit.exceptions, n - fit.agreement);
                assert!(rival(&fit.law) <= fit.rival_bound && fit.rival_bound < fit.agreement);
                0
            }
            Outcome::Ambiguous {
                first,
                second,
                agreement,
                maximal,
            } => {
                assert_ne!(first, second);
                check(&first, agreement);
                check(&second, agreement);
                assert!(!maximal || agreement >= most);
                1
            }
            Outcome::Withheld {
                law,
                agreement,
                rival_bound,
            } => {
                check(&law, agreement);
                assert!(rival(&law) <= rival_bound && agreement <= rival_bound);
                2
            }
            Outcome::Unsupported { law, agreement } => {
                check(&law, agreement);
                assert!(rival(&law) < agreement);
                3
            }
            Outcome::NoLaw => {
                assert!(most + budget < n);
                4
            }
            Outcome::Incomplete => 5,
        };
        tally.0[slot] += 1;
        // One unknown is always decided.
        assert!(family.unknowns() > 1 || !matches!(slot, 2 | 5));
    }
}

struct Draw(u64);
impl Draw {
    fn below(&mut self, base: u64) -> i128 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        i128::from((self.0 >> 33) % base)
    }
}

/// The published value of a law under a rounding rule.
fn published(law: &Law, inputs: [i128; MAX_INPUTS]) -> i128 {
    let (top, bottom) = law.evaluate(inputs).unwrap();
    match law.family.rounding {
        Rounding::Down => top.div_euclid(bottom),
        Rounding::Up => -(-top).div_euclid(bottom),
        Rounding::TowardZero => top / bottom,
        _ => (2 * top + bottom).div_euclid(2 * bottom),
    }
}

const RULES: [Rounding; 5] = [
    Rounding::Nearest,
    Rounding::Down,
    Rounding::Up,
    Rounding::TowardZero,
    Rounding::Everywhere,
];

/// Weighted inputs, whether they are divided, whether a constant is added,
/// and the reach of the box that the oracle searches.
const SHAPES: [(u8, bool, bool, i128); 8] = [
    (1, false, false, 60),
    (1, true, false, 90),
    (1, false, true, 24),
    (1, true, true, 24),
    (2, false, false, 24),
    (2, true, false, 24),
    (2, false, true, 9),
    (3, false, false, 9),
];

fn compare(cases: usize, count: usize, crowded: bool) -> [usize; 7] {
    let mut draw = Draw(7);
    let mut total = [0; 7];
    for (inputs, divided, constant, reach) in SHAPES {
        let mut tally = Tally::default();
        for case in 0..cases {
            let rounding = RULES[case % 5];
            if rounding == Rounding::Everywhere && divided && constant {
                continue;
            }
            let family = Family {
                inputs,
                divided,
                constant,
                step: [(1, 1), (1, 2), (2, 1), (2, 3)][case / 5 % 4],
                rounding,
            };
            let used = inputs as usize;
            let mut law = || Law {
                family,
                multiples: core::array::from_fn(|j| {
                    let multiple = draw.below(5) - 2;
                    if j < used {
                        multiple
                    } else {
                        0
                    }
                }),
                constant: if constant { draw.below(3) - 1 } else { 0 },
            };
            let laws = [law(), law()];
            let shared = [draw.below(2), draw.below(2), draw.below(2)];
            let rows: Vec<_> = (0..count)
                .map(|_| {
                    let mut inputs = [0; 3].map(|_| draw.below(11) - 5);
                    let apart = draw.below(4) == 0;
                    if crowded && !apart {
                        // Most rows share the value zero in some inputs.
                        for (x, shared) in inputs[..used].iter_mut().zip(shared) {
                            *x *= shared;
                        }
                    }
                    if divided && inputs[used] == 0 {
                        inputs[used] = 3;
                    }
                    let law = &laws[usize::from(crowded && draw.below(3) == 0)];
                    let mut output = published(law, inputs);
                    if draw.below(5) == 0 {
                        output += draw.below(7) - 3;
                    }
                    Row { inputs, output }
                })
                .collect();
            judge(family, &rows, reach, &mut tally);
        }
        for (sum, count) in total.iter_mut().zip(tally.0) {
            *sum += count;
        }
    }
    total
}

#[test]
fn outcomes_match_every_law_in_a_wide_box() {
    compare(80, 7, false);
    let total = compare(120, 11, true);
    // Every kind of answer occurs, apart from the rare missing support.
    let rare = 3;
    assert!(
        (0..7).all(|kind| kind == rare || total[kind] > 0),
        "{total:?}"
    );
}

const PERCENT: Family = Family {
    inputs: 1,
    divided: true,
    constant: false,
    step: (1, 1),
    rounding: Rounding::Nearest,
};

fn ratio(top: i128, bottom: i128, output: i128) -> Row {
    Row {
        inputs: [top, bottom, 0],
        output,
    }
}

#[test]
fn a_percentage_is_found_with_the_row_that_breaks_it() {
    // Percentages with one decimal, so outputs are tenths: weight 1000.
    let parts = [(1, 3), (2, 7), (5, 8), (49, 80), (7, 9), (13, 17), (3, 16)];
    let mut rows: Vec<_> = parts
        .iter()
        .map(|&(a, b)| ratio(a, b, (2_000 * a + b) / (2 * b)))
        .collect();
    let mut scratch = [0; 14];
    // 49/80 is 61.25%, a tie. Published as 61.2 or 61.3, it agrees.
    for tie in [613, 612] {
        rows[3].output = tie;
        let result = infer(PERCENT, &rows, 1, &mut scratch).unwrap();
        let Outcome::Unique(fit) = result.outcome else {
            panic!("the weight was not certified: {result:?}")
        };
        assert_eq!((fit.law.multiples, fit.agreement), ([1_000, 0, 0], 7));
        assert_eq!(fit.law.weight(0), Ok((1_000, 1)));
        assert_eq!(fit.law.evaluate([1, 3, 0]), Ok((1_000, 3)));
    }
    rows[5].output += 1;
    let Outcome::Unique(fit) = infer(PERCENT, &rows, 1, &mut scratch).unwrap().outcome else {
        panic!("one wrong row hid the weight")
    };
    let named: Vec<_> = fit.law.exceptions(&rows).collect();
    assert_eq!((fit.law.multiples[0], named), (1_000, vec![Ok(5)]));
    // 3/16 is a tie that went up and 49/80 one that went down. Together they
    // leave no other weight on a finer grid either.
    let fine = Family {
        step: (1, 1_000),
        ..PERCENT
    };
    assert_eq!(rows[6].output, 188);
    let Outcome::Unique(fit) = infer(fine, &rows, 1, &mut scratch).unwrap().outcome else {
        panic!("two opposite ties fix the weight")
    };
    assert_eq!(fit.law.weight(0), Ok((1_000, 1)));
    // Without ties many weights fit the same rows. The two reported ones
    // enclose all of them.
    (rows[3], rows[6]) = (ratio(4, 11, 364), ratio(8, 13, 615));
    let Outcome::Ambiguous {
        first,
        second,
        agreement: 6,
        maximal: true,
    } = infer(fine, &rows, 1, &mut scratch).unwrap().outcome
    else {
        panic!("neighbouring weights were hidden")
    };
    assert!(first.multiples[0] < 1_000_000 && second.multiples[0] > 1_000_000);
    let beyond = |law: &Law, by: i128| {
        let mut law = *law;
        law.multiples[0] += by;
        law.exceptions(&rows).count()
    };
    assert_eq!((beyond(&first, 0), beyond(&second, 0)), (1, 1));
    assert_eq!((beyond(&first, -1), beyond(&second, 1)), (2, 2));
}

#[test]
fn ties_can_go_on_beyond_the_two_reported_laws() {
    // An input that was rounded to zero allows every weight that is large
    // enough, so no tied law is the outermost one.
    let family = Family {
        divided: false,
        rounding: Rounding::Everywhere,
        ..PERCENT
    };
    let rows = [ratio(0, 0, 3); 3];
    let Outcome::Ambiguous {
        first,
        second,
        agreement: 3,
        maximal: true,
    } = infer(family, &rows, 0, &mut [0; 6]).unwrap().outcome
    else {
        panic!("many weights agree with every row")
    };
    for by in [0, 1, 1_000_000] {
        for (mut law, outward) in [(first, -by), (second, by)] {
            law.multiples[0] += outward;
            assert_eq!(law.exceptions(&rows).count(), 0);
        }
    }
}

#[test]
fn a_unique_law_stays_unique_on_whole_multiples_of_its_step() {
    // Four rows follow the weight 2 and five follow 4/3.
    let rows: Vec<_> = (1..=9)
        .map(|i| ratio(12 * i, 0, if i < 5 { 24 * i } else { 16 * i }))
        .collect();
    let weight = |step| {
        let family = Family {
            divided: false,
            step,
            ..PERCENT
        };
        match infer(family, &rows, 5, &mut [0; 18]).unwrap().outcome {
            Outcome::Unique(fit) => fit.law.weight(0).unwrap(),
            other => panic!("step {step:?} gave {other:?}"),
        }
    };
    assert_eq!([(1, 2), (1, 1), (2, 1)].map(weight), [(2, 1); 3]);
    // This step is coarser than 1/2 and contains 2, but also a better weight.
    assert_eq!(weight((2, 3)), (4, 3));
}

#[test]
fn stated_laws_follow_their_rounding_rule() {
    // Published values that agree with -5/2, -7/4, 0, 1/3 and 5/2.
    let published = |rounding, value: (i128, i128)| -> Vec<i128> {
        let law = Law {
            family: Family {
                rounding,
                ..PERCENT
            },
            multiples: [1, 0, 0],
            // Ignored, because the family has no constant.
            constant: 9,
        };
        let row = |output| ratio(value.0, value.1, output);
        assert_eq!(law.evaluate([value.0, value.1, 0]), Ok(value));
        (-4..=4)
            .filter(|&y| law.matches(&row(y)) == Ok(true))
            .collect()
    };
    let values = [(-5, 2), (-7, 4), (0, 1), (1, 3), (5, 2)];
    for (rounding, expected) in [
        (
            Rounding::Nearest,
            [vec![-3, -2], vec![-2], vec![0], vec![0], vec![2, 3]],
        ),
        (
            Rounding::Down,
            [vec![-3], vec![-2], vec![0], vec![0], vec![2]],
        ),
        (
            Rounding::Up,
            [vec![-2], vec![-1], vec![0], vec![1], vec![3]],
        ),
        (
            Rounding::TowardZero,
            [vec![-2], vec![-1], vec![0], vec![0], vec![2]],
        ),
    ] {
        assert_eq!(values.map(|value| published(rounding, value)), expected);
    }
    // -5/2 could be any quotient of [-5.5, -4.5] and [1.5, 2.5].
    let wide = published(Rounding::Everywhere, (-5, 2));
    assert_eq!(wide, [-4, -3, -2]);
}

#[test]
fn values_that_exceed_the_arithmetic_are_refused() {
    let mut rows = [1, 2, 3, 4, 5].map(|x| ratio(x, 7, x));
    let mut scratch = [0; 10];
    rows[2].output = i128::MAX;
    let refused = Err(Refusal::Overflow);
    assert_eq!(infer(PERCENT, &rows, 1, &mut scratch), refused);
    // Several unknowns leave such rows out of the groups that bound a weight.
    // A law can still not be checked on them, so nothing is claimed.
    let sum = Family {
        inputs: 2,
        divided: false,
        ..PERCENT
    };
    let result = infer(sum, &rows, 1, &mut scratch).unwrap();
    assert_eq!(result.outcome, Outcome::Incomplete);
    assert!(result.evidence.unresolved > 0);
    // A row can be counted although the law found cannot be evaluated on it.
    // It is then named as an error and not left out.
    let mut rows = [1, 2, 3, 4, 5].map(|x| ratio(x, 1, 1_000 * x));
    rows[4] = ratio(1 << 120, 1, 0);
    let Outcome::Unique(fit) = infer(PERCENT, &rows, 1, &mut scratch).unwrap().outcome else {
        panic!("one unusable row hid the weight")
    };
    assert_eq!((fit.law.multiples[0], fit.exceptions), (1_000, 1));
    let named: Vec<_> = fit.law.exceptions(&rows).collect();
    assert_eq!(named, [Err(Refusal::Overflow)]);
    // Twice this weight is the least i128, which has no absolute value.
    let law = Law {
        family: Family {
            rounding: Rounding::Everywhere,
            ..PERCENT
        },
        multiples: [i128::MIN / 2, 0, 0],
        constant: 0,
    };
    assert_eq!(law.matches(&ratio(0, 7, 0)), Err(Refusal::Overflow));
}

#[test]
fn bounds_are_refused_before_any_search() {
    let rows = [1, 2, 3, 4, 5].map(|x| ratio(x, 7, x));
    let mut scratch = [0; 10];
    let mut refused = |family, rows: &[Row], budget, length| {
        infer(family, rows, budget, &mut scratch[..length]).err()
    };
    assert_eq!(refused(PERCENT, &rows, 3, 10), None);
    let invalid = Some(Refusal::Invalid);
    for family in [
        Family {
            inputs: 0,
            ..PERCENT
        },
        Family {
            inputs: 3,
            ..PERCENT
        },
        Family {
            inputs: 4,
            divided: false,
            ..PERCENT
        },
        Family {
            step: (0, 1),
            ..PERCENT
        },
        Family {
            step: (1, -1),
            ..PERCENT
        },
        Family {
            constant: true,
            rounding: Rounding::Everywhere,
            ..PERCENT
        },
    ] {
        assert_eq!(refused(family, &rows, 1, 10), invalid);
        let law = Law {
            family,
            multiples: [1, 0, 0],
            constant: 0,
        };
        assert_eq!(law.matches(&rows[0]), Err(Refusal::Invalid));
        assert_eq!(law.evaluate(rows[0].inputs), Err(Refusal::Invalid));
    }
    assert_eq!(refused(PERCENT, &rows, 4, 10), invalid);
    assert_eq!(refused(PERCENT, &rows, 1, 9), invalid);
    assert_eq!(
        refused(PERCENT, &rows[..1], 0, 10),
        Some(Refusal::Insufficient)
    );
    let mut undefined = rows;
    undefined[4].inputs[1] = 0;
    assert_eq!(refused(PERCENT, &undefined, 1, 10), invalid);
    // Every weight fits when all inputs are zero.
    let same = [ratio(0, 7, 0); 5];
    assert_eq!(
        refused(PERCENT, &same, 1, 10),
        Some(Refusal::Unidentifiable)
    );
}
