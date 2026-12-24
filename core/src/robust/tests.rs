//! Small tables are compared with an oracle that never interpolates. It uses
//! only the ranks of integer matrices of a few rows.
extern crate std;
use super::*;
use crate::polynomial;
use std::{vec, vec::Vec};

/// A constant, at most three features and the output.
type Line = [i64; MAX_FEATURES + 1];

fn rank(mut lines: [Line; MAX_FEATURES + 1], width: usize) -> usize {
    let mut rank = 0;
    for column in 0..width {
        let Some(pivot) = (rank..lines.len()).find(|&r| lines[r][column] != 0) else {
            continue;
        };
        lines.swap(rank, pivot);
        let head = lines[rank];
        for line in &mut lines[rank + 1..] {
            let factor = line[column];
            for (value, h) in line.iter_mut().zip(head) {
                *value = *value * head[column] - h * factor;
            }
        }
        rank += 1;
    }
    rank
}

/// Agreement sets of all laws determined by p rows, and the size of the
/// largest set that satisfies infinitely many laws. Such a set belongs to p-1
/// independent rows whenever any p rows are independent.
fn oracle(family: Family, rows: &[Row]) -> (Vec<u32>, usize) {
    let p = family.features();
    let lines: Vec<Line> = rows
        .iter()
        .map(|row| {
            let x = row.inputs.map(|x| x as i64);
            let mut line = [0; MAX_FEATURES + 1];
            for (j, slot) in line[..p].iter_mut().enumerate() {
                *slot = match family {
                    Family::Polynomial { .. } => x[0].pow(j as u32),
                    Family::Affine { .. } => [1, x[0], x[1], x[2]][j],
                };
            }
            line[p] = row.output as i64;
            line
        })
        .collect();
    let (mut laws, mut deficient) = (Vec::new(), 0);
    for set in 1u32..1 << rows.len() {
        let size = set.count_ones() as usize;
        if size > p || size + 1 < p {
            continue;
        }
        let mut chosen = [[0; MAX_FEATURES + 1]; MAX_FEATURES + 1];
        let members = (0..rows.len()).filter(|i| set >> i & 1 == 1);
        for (slot, i) in chosen.iter_mut().zip(members) {
            *slot = lines[i];
        }
        if rank(chosen, p) < size {
            continue;
        }
        let mut agreeing = 0;
        for (i, &line) in lines.iter().enumerate() {
            chosen[MAX_FEATURES] = line;
            agreeing |= u32::from(rank(chosen, p + 1) == size) << i;
        }
        if size == p {
            laws.push(agreeing);
        } else {
            deficient = deficient.max(agreeing.count_ones() as usize);
        }
    }
    laws.sort_unstable();
    laws.dedup();
    (laws, deficient)
}

fn agreement_set(law: &Law, rows: &[Row]) -> u32 {
    let mut set = (1u32 << rows.len()) - 1;
    for i in law.exceptions(rows) {
        set &= !(1 << i.unwrap());
    }
    set
}

/// Counts of unique, ambiguous, withheld, unsupported, absent, incomplete and
/// unidentifiable outcomes.
#[derive(Debug, Default, Eq, PartialEq)]
struct Tally([usize; 7]);

fn judge(family: Family, rows: &[Row], tally: &mut Tally) {
    let p = family.features();
    let n = rows.len();
    let (laws, deficient) = oracle(family, rows);
    let size = |set: u32| set.count_ones() as usize;
    let most = laws.iter().map(|&a| size(a)).max().unwrap_or(0);
    let distinct_inputs = |set: u32| {
        let mut seen: Vec<_> = (0..n)
            .filter(|i| set >> i & 1 == 1)
            .map(|i| rows[i].inputs)
            .collect();
        seen.sort_unstable();
        seen.dedup();
        seen.len()
    };
    // The best law other than one named law, including undetermined ones.
    let rival = |set: u32| {
        let others = laws.iter().filter(|&&a| a != set).map(|&a| size(a));
        others.chain([deficient]).max().unwrap()
    };
    for budget in 0..n - p {
        let mut scratch = vec![0; n];
        let slot = match infer(family, rows, budget, &mut scratch) {
            Err(refusal) => {
                assert_eq!(refusal, Refusal::Unidentifiable);
                assert!(laws.is_empty());
                6
            }
            Ok(Inference { outcome, evidence }) => {
                assert_eq!(evidence.unresolved, 0);
                assert!(evidence.contradictions <= n - most.max(deficient));
                match outcome {
                    Outcome::Unique(fit) => {
                        let set = agreement_set(&fit.law, rows);
                        assert!(laws.contains(&set));
                        let (numerators, denominator) = fit.law.coefficients().unwrap();
                        let given = Law::given(family, numerators, denominator).unwrap();
                        assert_eq!(given.coefficients(), Ok((numerators, denominator)));
                        assert_eq!(agreement_set(&given, rows), set);
                        assert_eq!((size(set), n - size(set)), (fit.agreement, fit.exceptions));
                        assert!(fit.exceptions <= budget);
                        assert!(rival(set) <= fit.rival_bound && fit.rival_bound < most);
                        assert_eq!(fit.agreement, most);
                        assert!(distinct_inputs(set) > p);
                        assert!(fit.exhaustive || fit.algebraic);
                        0
                    }
                    Outcome::Ambiguous {
                        first,
                        second,
                        agreement,
                        maximal,
                    } => {
                        let sets = [first, second].map(|law| agreement_set(&law, rows));
                        assert_ne!(first.coefficients(), second.coefficients());
                        assert_ne!(sets[0], sets[1]);
                        for set in sets {
                            assert!(laws.contains(&set) && size(set) == agreement);
                        }
                        assert!(agreement + budget >= n);
                        assert!(!maximal || agreement == most);
                        1
                    }
                    Outcome::Withheld {
                        law,
                        agreement,
                        rival_bound,
                    } => {
                        let set = agreement_set(&law, rows);
                        assert!(laws.contains(&set) && size(set) == agreement);
                        assert!(rival(set) <= rival_bound && agreement <= rival_bound);
                        2
                    }
                    Outcome::Unsupported { law, agreement } => {
                        let set = agreement_set(&law, rows);
                        assert!(laws.contains(&set) && size(set) == agreement);
                        assert!(rival(set) < agreement && agreement == most);
                        assert_eq!(distinct_inputs(set), p);
                        3
                    }
                    Outcome::NoLaw => {
                        assert!(most.max(deficient) + budget < n);
                        4
                    }
                    Outcome::Incomplete => 5,
                }
            }
        };
        tally.0[slot] += 1;
        // A shorter scratch slice may weaken a certificate, never falsify it.
        if let Ok(Inference {
            outcome: Outcome::Unique(fit),
            ..
        }) = infer(family, rows, budget, &mut [])
        {
            assert_eq!((slot, fit.agreement), (0, most));
        }
    }
}

/// All assignments of `n` digits below `base`, with the first digit zero.
fn words(n: usize, base: usize) -> impl Iterator<Item = Vec<i128>> {
    (0..base.pow(n as u32 - 1)).map(move |mut code| {
        let mut word = vec![0; n];
        for digit in &mut word[1..] {
            *digit = (code % base) as i128;
            code /= base;
        }
        word
    })
}

fn rows_of(inputs: &[[i128; MAX_INPUTS]], outputs: &[i128]) -> Vec<Row> {
    inputs
        .iter()
        .zip(outputs)
        .map(|(&inputs, &output)| Row { inputs, output })
        .collect()
}

#[test]
fn one_input_outcomes_match_the_rank_oracle_with_repeated_inputs() {
    let run = |degree, n, inputs, outputs| {
        let mut tally = Tally::default();
        for x in words(n, inputs) {
            let x: Vec<_> = x.iter().map(|&x| [x, 0, 0]).collect();
            for y in words(n, outputs) {
                judge(Family::Polynomial { degree }, &rows_of(&x, &y), &mut tally);
            }
        }
        tally
    };
    let counts = [run(0, 4, 2, 3), run(1, 5, 3, 3), run(2, 5, 4, 2)];
    let datasets = [8 * 27, 81 * 81, 256 * 16];
    for ((tally, datasets), budgets) in counts.iter().zip(datasets).zip([3, 3, 2]) {
        assert_eq!(tally.0.iter().sum::<usize>(), datasets * budgets);
        assert!(tally.0[0] > 0 && tally.0[4] > 0);
    }
}

#[test]
fn distinct_inputs_decide_the_whole_unique_decoding_radius() {
    // Shuffled inputs exercise the sorted and monotone bounds differently.
    for order in [[0, 1, 2, 3, 4, 5, 6], [3, 0, 5, 1, 6, 2, 4]] {
        for (degree, n, base) in [(0, 5, 3), (1, 6, 3), (2, 6, 3), (2, 7, 2)] {
            let family = Family::Polynomial { degree };
            let p = family.features();
            let x: Vec<_> = order[..n].iter().map(|&x| [x, 0, 0]).collect();
            for y in words(n, base) {
                let rows = rows_of(&x, &y);
                let (laws, _) = oracle(family, &rows);
                let most = laws.iter().map(|a| a.count_ones()).max().unwrap() as usize;
                judge(family, &rows, &mut Tally::default());
                for budget in 0..=((n - p) / 2).min(n - p - 1) {
                    let outcome = infer(family, &rows, budget, &mut []).unwrap().outcome;
                    if most + budget >= n {
                        assert!(matches!(outcome, Outcome::Unique(fit) if fit.agreement == most));
                    } else {
                        assert_eq!(outcome, Outcome::NoLaw);
                    }
                }
            }
        }
    }
}

#[test]
fn several_input_outcomes_match_the_rank_oracle() {
    // Every choice of six rows on the unit square, first row at the origin.
    let mut tally = Tally::default();
    for cells in words(6, 4) {
        let x: Vec<_> = cells.iter().map(|&c| [c % 2, c / 2, 0]).collect();
        for y in words(6, 2).step_by(3) {
            judge(Family::Affine { inputs: 2 }, &rows_of(&x, &y), &mut tally);
        }
    }
    assert_eq!(tally.0.iter().sum::<usize>(), 1_024 * 11 * 3);
    assert!(tally.0[0] > 0 && tally.0[2] > 0 && tally.0[6] > 0);
    // A deterministic sample of seven rows on a 3x3x3 cube.
    let mut state = 1u64;
    let mut draw = |base: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        i128::from((state >> 33) % base)
    };
    let mut tally = Tally::default();
    for _ in 0..1_500 {
        let x: Vec<_> = (0..7).map(|_| [draw(3), draw(3), draw(3)]).collect();
        let c = [draw(3), draw(3), draw(3)];
        let y: Vec<_> = x
            .iter()
            .map(|x| (0..3).map(|j| c[j] * x[j]).sum::<i128>() + draw(5) / 4)
            .collect();
        judge(Family::Affine { inputs: 3 }, &rows_of(&x, &y), &mut tally);
    }
    assert!(tally.0[0] > 0);
}

#[test]
fn zero_budget_agrees_with_the_exact_learner() {
    let family = Family::Polynomial { degree: 2 };
    for code in 0..11i128.pow(4) {
        let y = [code % 11, code / 11 % 11, code / 121 % 11, code / 1331];
        let mut learner = polynomial::Learner::default();
        let mut consistent = true;
        for (x, &y) in y.iter().enumerate() {
            consistent &= learner.push(x as i128, y - 5).is_ok();
        }
        let rows: Vec<_> = (0..4).map(|x| Row::single(x as i128, y[x] - 5)).collect();
        let outcome = infer(family, &rows, 0, &mut []).unwrap().outcome;
        match learner.infer() {
            Ok(law) if consistent => {
                let Outcome::Unique(fit) = outcome else {
                    panic!("exact law was not recovered")
                };
                for x in -3..8 {
                    let expected = law.evaluate(x).unwrap();
                    assert_eq!(fit.law.evaluate([x, 0, 0]), Ok(expected));
                }
            }
            _ => assert_eq!(outcome, Outcome::NoLaw),
        }
    }
}

#[test]
fn large_and_sentinel_values_are_named_without_overflow() {
    // Seconds since 1970 against milliseconds, with one sentinel, one unit
    // error and one shifted reading.
    let mut rows: Vec<_> = (0..40)
        .map(|k| {
            let seconds = 1_700_000_000 + 61 * k;
            Row::single(seconds, 1_000 * seconds + 7)
        })
        .collect();
    rows[0].output = i128::MIN;
    rows[17].output /= 1_000;
    rows[31].output += 1;
    for degree in [1, 2] {
        let family = Family::Polynomial { degree };
        let result = infer(family, &rows, 5, &mut []).unwrap();
        let Outcome::Unique(fit) = result.outcome else {
            panic!("law was not certified: {result:?}")
        };
        let named: Result<Vec<_>, _> = fit.law.exceptions(&rows).collect();
        assert_eq!(named, Ok(vec![0, 17, 31]));
        assert_eq!(fit.law.evaluate([0; 3]), Ok((7, 1)));
        assert!(fit.exhaustive && fit.algebraic);
        assert_eq!(fit.rival_bound, usize::from(degree) + 3);
    }
    // Equations of a small law are divided by their common factor, so inputs
    // whose cubes exceed i128 do not prevent an exact answer.
    let mut far: Vec<_> = (0..12i128)
        .map(|k| {
            let x = (k * k + 1) * 300_000_000_000_007;
            Row::single(x, 3 * x * x - 5 * x + 11)
        })
        .collect();
    far[2].output -= 4;
    let family = Family::Polynomial { degree: 2 };
    let result = infer(family, &far, 3, &mut []).unwrap();
    let Outcome::Unique(fit) = result.outcome else {
        panic!("law was not certified: {result:?}")
    };
    assert_eq!(fit.law.coefficients(), Ok(([11, -5, 3, 0], 1)));
    assert_eq!(fit.law.exceptions(&far).next(), Some(Ok(2)));
    // Residues also prove absence when every exact determinant overflows.
    let wide: Vec<_> = (0..12i128)
        .map(|k| Row {
            inputs: [
                k * ((1 << 100) + 1),
                k * k * ((1 << 99) + 3),
                k * k * k * ((1 << 98) + 5),
            ],
            output: (k % 5) << 90 | 1,
        })
        .collect();
    let result = infer(Family::Affine { inputs: 3 }, &wide, 1, &mut []).unwrap();
    assert_eq!(result.outcome, Outcome::NoLaw);
    // Small coefficients are recovered from residues and confirmed exactly,
    // here with an odd and an even denominator.
    let family = Family::Affine { inputs: 3 };
    let mapped = |output: &dyn Fn([i128; 3]) -> i128| -> Vec<Row> {
        let row = |row: &Row| Row {
            output: output(row.inputs),
            ..*row
        };
        wide.iter().map(row).collect()
    };
    for (divisor, c) in [(3, [2, -7, 1]), (4, [3, 5, -9])] {
        // The inputs are multiples of the divisor, so outputs are integers.
        let mut rows = mapped(&|x| x[0] * c[0] + x[1] * c[1] + x[2] * c[2]);
        for row in &mut rows {
            row.inputs = row.inputs.map(|x| x * divisor);
        }
        rows[3].output += 1;
        let result = infer(family, &rows, 1, &mut []).unwrap();
        let Outcome::Unique(fit) = result.outcome else {
            panic!("law was not certified: {result:?}")
        };
        let expected = ([0, c[0], c[1], c[2]], divisor);
        assert_eq!(fit.law.coefficients(), Ok(expected));
        assert_eq!(fit.law.exceptions(&rows).next(), Some(Ok(3)));
    }
    // A large coefficient is not recovered. The law is neither reported nor
    // declared absent.
    let steep: Vec<_> = (0..12i128)
        .map(|k| {
            let odd = [(1 << 47) + 1, (1 << 46) + 3, (1 << 45) + 5];
            let inputs = [k * odd[0], k * k * odd[1], k * k * k * odd[2]];
            Row {
                inputs,
                output: (inputs[0] << 70) + inputs[1] + inputs[2],
            }
        })
        .collect();
    let result = infer(family, &steep, 1, &mut []).unwrap();
    assert_eq!(result.outcome, Outcome::Incomplete);
    assert!(result.evidence.unresolved > 0);
    // Determinants divisible by 2^128 hide independence, which is refused.
    let even: Vec<_> = (0..12i128)
        .map(|k| Row {
            inputs: [k << 90, (k * k) << 90, 0],
            output: k,
        })
        .collect();
    let family = Family::Affine { inputs: 2 };
    assert_eq!(
        infer(family, &even, 1, &mut []),
        Err(Refusal::Unidentifiable)
    );
}

#[test]
fn ties_missing_support_and_unproven_answers_stay_explicit() {
    let line = Family::Polynomial { degree: 1 };
    // Four rows follow y = x and four follow y = -x. They share x = 0.
    let tied: Vec<_> = [(1, 1), (1, -1), (2, 2), (2, -2), (3, 3), (3, -3), (0, 0)]
        .map(|(x, y)| Row::single(x, y))
        .to_vec();
    let mut scratch = [0; 7];
    let Outcome::Ambiguous {
        agreement, maximal, ..
    } = infer(line, &tied, 4, &mut scratch).unwrap().outcome
    else {
        panic!("a tie was hidden")
    };
    assert_eq!((agreement, maximal), (4, true));
    assert_eq!(
        infer(line, &tied, 2, &mut scratch).unwrap().outcome,
        Outcome::NoLaw
    );

    // Two inputs determine a line but leave nothing for it to predict.
    let bare = [(0, 1), (0, 1), (1, 3), (1, 3)].map(|(x, y)| Row::single(x, y));
    assert!(matches!(
        infer(line, &bare, 0, &mut scratch).unwrap().outcome,
        Outcome::Unsupported { agreement: 4, .. }
    ));

    // Six repeats leave two determining groups for the tied slopes 5 and 6.
    let mut split = vec![Row::single(0, 0); 6];
    split.extend([Row::single(1, 5), Row::single(1, 6)]);
    let mut scratch = [0; 8];
    assert!(matches!(
        infer(line, &split, 1, &mut scratch).unwrap().outcome,
        Outcome::Ambiguous { agreement: 7, .. }
    ));

    // One row with another input leaves a single group, and one exception
    // could belong to it, so y = 5x is withheld. With space to extend laws at
    // the repeated input, it is proven to be the only best law.
    let thin = [0, 0, 0, 0, 1, 0, 0].map(|x| Row::single(x, 5 * x));
    let mut thin = thin.to_vec();
    thin[6].output = 9;
    assert!(matches!(
        infer(line, &thin, 1, &mut []).unwrap().outcome,
        Outcome::Withheld {
            agreement: 6,
            rival_bound: 6,
            ..
        }
    ));
    assert!(matches!(
        infer(line, &thin, 1, &mut scratch).unwrap().outcome,
        Outcome::Unsupported { agreement: 6, .. }
    ));
}

#[test]
fn crowded_inputs_match_the_rank_oracle() {
    // Seven rows follow 1 + x and seven follow 3x/2, which shares only the
    // rows at x = 2. Neither may hide the other.
    let points = [(0, 0), (2, 3), (1, 2), (0, 0), (2, -1), (2, 3)];
    let more = [(0, 0), (0, 1), (0, 1), (0, 0), (2, 3), (0, 1)];
    let rows = [points, more].concat();
    let rows: Vec<_> = rows.iter().map(|&(x, y)| Row::single(x, y)).collect();
    let line = Family::Polynomial { degree: 1 };
    assert!(matches!(
        infer(line, &rows, 5, &mut [0; 12]).unwrap().outcome,
        Outcome::Ambiguous { agreement: 7, .. }
    ));

    // Most rows share some inputs, and other laws compete on the rest.
    let mut state = 11u64;
    let mut draw = |base: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        i128::from((state >> 33) % base)
    };
    for (family, n) in [
        (line, 11),
        (Family::Polynomial { degree: 2 }, 11),
        (Family::Affine { inputs: 2 }, 11),
        (Family::Affine { inputs: 3 }, 10),
    ] {
        let mut tally = Tally::default();
        for _ in 0..250 {
            let shared = [draw(2), draw(2), draw(2)];
            let share = 2 + draw(9);
            let laws = [0; 3].map(|_| [0; 4].map(|_| draw(3) - 1));
            let rows: Vec<_> = (0..n)
                .map(|_| {
                    let crowded = draw(12) < share;
                    let mut inputs = [draw(3), draw(3), draw(3)];
                    for (j, x) in inputs.iter_mut().enumerate() {
                        if crowded && shared[j] == 1 || j >= family.inputs() {
                            *x = 0;
                        }
                    }
                    let c = laws[if crowded { 0 } else { draw(3) as usize }];
                    let noise = if draw(8) == 0 { draw(3) } else { 0 };
                    let terms: i128 = (0..3).map(|j| c[j] * inputs[j]).sum();
                    let output = terms + noise + if crowded { 0 } else { c[3] };
                    Row { inputs, output }
                })
                .collect();
            judge(family, &rows, &mut tally);
        }
        let decided = tally.0[0] + tally.0[1] + tally.0[3] + tally.0[4];
        assert!(decided > 2 * (tally.0[2] + tally.0[5]), "{:?}", tally.0);
    }
}

#[test]
fn small_contradictions_prove_absence_where_determining_groups_are_rare() {
    // The second input is zero except on three rows, so at most three disjoint
    // determining groups exist. The other rows still contradict each other.
    let family = Family::Affine { inputs: 2 };
    let mut rows = [Row::default(); 80];
    for (i, row) in rows.iter_mut().enumerate() {
        let x = i as i128;
        row.inputs = [x % 40, i128::from(i % 29 == 7), 0];
        row.output = x * x * x % 101;
    }
    let result = infer(family, &rows, 10, &mut []).unwrap();
    assert_eq!(result.outcome, Outcome::NoLaw);
    assert_eq!(result.evidence.contradictions, 11);
    // The same rows with a law are not refused.
    for row in &mut rows {
        row.output = 3 * row.inputs[0] - 5 * row.inputs[1] + 1;
    }
    let Outcome::Unique(fit) = infer(family, &rows, 2, &mut []).unwrap().outcome else {
        panic!("a law supported by three rows off the hyperplane");
    };
    assert_eq!(fit.law.coefficients(), Ok(([1, 3, -5, 0], 1)));
    assert_eq!(fit.rival_bound, 77);
}

#[test]
fn supplied_laws_receive_the_same_certificate() {
    // total = a + b, stated in advance, with one wrong total.
    let family = Family::Affine { inputs: 2 };
    let mut rows: Vec<_> = (0..9i128)
        .map(|k| Row {
            inputs: [k * k, 7 * k % 5, -1],
            output: k * k + 7 * k % 5,
        })
        .collect();
    rows[4].output += 10;
    let law = Law::given(family, [0, 3, 3, 0], 3).unwrap();
    assert_eq!(law.coefficients(), Ok(([0, 1, 1, 0], 1)));
    let certificate = certify(&law, &rows, &mut []).unwrap();
    assert_eq!((certificate.agreement, certificate.exceptions), (8, 1));
    assert!(certificate.unique() && certificate.supported);
    assert_eq!(law.exceptions(&rows).next(), Some(Ok(4)));
    // An acquired law is the same function in another frame.
    let Outcome::Unique(fit) = infer(family, &rows, 2, &mut []).unwrap().outcome else {
        panic!("sum was not certified")
    };
    assert_eq!(fit.law.coefficients(), law.coefficients());
    for row in &rows {
        assert_eq!(fit.law.evaluate(row.inputs), law.evaluate(row.inputs));
    }
    // A constant column does not separate laws, so nothing is certified.
    let flat = Family::Affine { inputs: 3 };
    assert_eq!(infer(flat, &rows, 2, &mut []), Err(Refusal::Unidentifiable));
    let law = Law::given(flat, [0, 1, 1, 0], 1).unwrap();
    assert!(!certify(&law, &rows, &mut []).unwrap().unique());
}

#[test]
fn bounds_are_refused_before_any_search() {
    let rows = [Row::single(0, 0); 4];
    let line = Family::Polynomial { degree: 1 };
    for family in [
        Family::Polynomial { degree: 3 },
        Family::Affine { inputs: 0 },
        Family::Affine { inputs: 4 },
    ] {
        assert_eq!(infer(family, &rows, 0, &mut []), Err(Refusal::Invalid));
        assert_eq!(interpolate(family, &rows, &[0]), Err(Refusal::Invalid));
        assert_eq!(Law::given(family, [0; 4], 1), Err(Refusal::Invalid));
    }
    assert_eq!(infer(line, &rows, 2, &mut []), Err(Refusal::Invalid));
    assert_eq!(
        infer(line, &rows[..2], 0, &mut []),
        Err(Refusal::Insufficient)
    );
    assert_eq!(infer(line, &rows, 1, &mut []), Err(Refusal::Unidentifiable));
    assert_eq!(Law::given(line, [0, 0, 1, 0], 1), Err(Refusal::Invalid));
    assert_eq!(Law::given(line, [0; 4], 0), Err(Refusal::Invalid));
    assert_eq!(interpolate(line, &rows, &[0, 4]), Err(Refusal::Invalid));
    assert_eq!(interpolate(line, &rows, &[0, 1]), Ok(None));
    let law = Law::given(line, [1, i128::MAX, 0, 0], 2).unwrap();
    assert_eq!(law.evaluate([2, 0, 0]), Err(Refusal::Overflow));
    assert_eq!(law.matches(&Row::single(1, 0)), Ok(false));
    assert!(core::mem::size_of::<Law>() <= 160);
}
