//! A state table gives the population of twelve places in 2000 and 2010 and the
//! change in percent, rounded to two decimals. Eleven rows follow one rule. It
//! is acquired from the rows and proven to be the only one on its step. The
//! twelfth row is named, and the rule shows which population would fit.
//!
//! Rows: Washington State Office of Financial Management, Population and
//! Housing, 2000 and 2010, https://data.wa.gov/d/tx5i-i2ja
//! Retrieved on 24 December 2026. Public domain. The last twelve of its 281
//! rows are copied unchanged.
use soul_runtime::robust::{Outcome, Row};
use soul_runtime::rounded::{infer, Family, Rounding};

/// Place, population in 2000 and in 2010, published change in percent.
const PLACES: [(&str, i128, i128, &str); 12] = [
    ("Sammamish", 34104, 45780, "34.24"),
    ("South Bend", 1807, 1637, "-9.41"),
    ("Kittitas", 1105, 1381, "24.98"),
    ("Yacolt", 1055, 1566, "48.44"),
    ("Toppenish", 8946, 8949, "0.03"),
    ("Marysville", 25315, 60020, "137.09"),
    ("Port Orchard", 7693, 11144, "44.86"),
    ("North Bend", 4746, 5731, "20.75"),
    ("Ellensburg", 15414, 18174, "17.91"),
    ("Reardan", 608, 571, "-6.09"),
    ("Aberdeen", 16461, 16896, "2.64"),
    ("Albion", 616, 800, "-6.01"),
];

/// One unit is the last published digit, so 34.24% is 3424.
fn hundredths(percent: &str) -> i128 {
    percent.replace('.', "").parse().expect("two decimals")
}

fn main() {
    let rows = PLACES.map(|(_, before, after, change)| Row {
        inputs: [after, before, 0],
        output: hundredths(change),
    });

    // weight * after / before + constant, rounded to the nearest hundredth.
    // Both numbers are unknown and whole, and one of the twelve rows may
    // disagree.
    let change = Family {
        inputs: 1,
        divided: true,
        constant: true,
        step: (1, 1),
        rounding: Rounding::Nearest,
    };
    let result = infer(change, &rows, 1, &mut [0; 24]).expect("usable rows");
    let Outcome::Unique(fit) = result.outcome else {
        panic!("not proven: {:?}", result.outcome)
    };
    // 100.00 * after / before - 100.00
    assert_eq!((fit.law.multiples[0], fit.law.constant), (10_000, -10_000));
    let (agree, rival) = (fit.agreement, fit.rival_bound);
    println!("change = 100% * after / before - 100% on {agree} of 12 rows");
    println!("Proven: any other whole weight and constant fit at most {rival}");

    let named: Vec<usize> = fit.law.exceptions(&rows).map(Result::unwrap).collect();
    assert_eq!(named.len(), 1);
    let (place, before, after, published) = PLACES[named[0]];
    let (top, bottom) = fit.law.evaluate(rows[named[0]].inputs).expect("in range");
    let rule = top as f64 / bottom as f64 / 100.0;
    println!("{place} disagrees: {before} to {after} is {rule:.2}%, not {published}%");

    // Which population in 2010 would agree with the published change?
    let fitting: Vec<i128> = (0..=1_000)
        .filter(|&after| {
            let row = Row {
                inputs: [after, before, 0],
                output: hundredths(published),
            };
            fit.law.matches(&row) == Ok(true)
        })
        .collect();
    println!("Only {fitting:?} would give {published}%");
    // The Census Bureau counted 579 people in Albion in 2010:
    // https://www2.census.gov/programs-surveys/popest/datasets/2010-2019/cities/totals/sub-est2019_53.csv
    assert_eq!((place, fitting), ("Albion", vec![579]));
}
