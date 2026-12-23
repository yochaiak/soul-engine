//! The two parts of the U.S. public debt add up to the published total on
//! eleven of these twelve days. The rule is acquired from the rows, proven to
//! be the only one that fits, and the day that disagrees is named.
//!
//! Rows: U.S. Department of the Treasury, Bureau of the Fiscal Service, Debt
//! to the Penny, https://fiscaldata.treasury.gov/datasets/debt-to-the-penny/
//! Retrieved on 23 December 2026. A U.S. Government work, offered free and
//! without restriction. Twelve consecutive days are copied unchanged.
use soul_runtime::robust::{infer, Family, Outcome, Row};

/// Date, debt held by the public, intragovernmental holdings, published total.
#[rustfmt::skip]
const DAYS: [[&str; 4]; 12] = [
    ["2011-01-25", "9415106119260.54", "4652366015858.11", "14067472135118.65"],
    ["2011-01-26", "9414993965006.02", "4645017264550.36", "14060011229556.38"],
    ["2011-01-27", "9410276848548.23", "4649132311130.19", "14059409159678.42"],
    ["2011-01-28", "9412882434158.15", "4643629929471.20", "14056512363629.35"],
    ["2011-01-31", "9485416860164.29", "4645634195846.55", "14131051056010.84"],
    ["2011-02-01", "9482575172379.45", "4627267706524.08", "14109842878903.50"],
    ["2011-02-02", "9482735273832.17", "4633777159576.52", "14116512433408.69"],
    ["2011-02-03", "9470979051382.32", "4629447969498.62", "14100427020880.94"],
    ["2011-02-04", "9471076036751.63", "4628747634553.43", "14099823671305.06"],
    ["2011-02-07", "9471051926030.05", "4632969811221.48", "14104021737251.53"],
    ["2011-02-08", "9471150634328.07", "4639270175734.21", "14110420810062.28"],
    ["2011-02-09", "9471221510094.19", "4627567603687.13", "14098789113781.32"],
];

/// Whole cents. Every amount has two decimals, so nothing is rounded.
fn cents(dollars: &str) -> i128 {
    dollars.replace('.', "").parse().expect("dollars and cents")
}

fn main() {
    let rows = DAYS.map(|[_, public, intragovernmental, total]| Row {
        inputs: [cents(public), cents(intragovernmental), 0],
        output: cents(total),
    });

    // The family is supplied and its coefficients are not. At most two of the
    // twelve days may disagree.
    let two_parts = Family::Affine { inputs: 2 };
    let result = infer(two_parts, &rows, 2, &mut []).expect("usable rows");
    let Outcome::Unique(fit) = result.outcome else {
        panic!("not proven: {:?}", result.outcome)
    };
    // (0 + 1*public + 1*intragovernmental) / 1
    assert_eq!(fit.law.coefficients(), Ok(([0, 1, 1, 0], 1)));
    let (agree, rival) = (fit.agreement, fit.rival_bound);
    println!("total = public + intragovernmental on {agree} of 12 days");
    println!("Proven: any other such rule holds on at most {rival} days");

    let mut named = Vec::new();
    for i in fit.law.exceptions(&rows) {
        let i = i.expect("exact comparison");
        let (parts, _) = fit.law.evaluate(rows[i].inputs).expect("in range");
        let (day, below) = (DAYS[i][0], parts - rows[i].output);
        println!("{day} disagrees: the total is {below} cents below its parts");
        named.push(day);
    }
    assert_eq!(named, ["2011-02-01"]);

    // Absence is proven as well. It is never assumed because a search failed.
    let one_part = Family::Affine { inputs: 1 };
    let result = infer(one_part, &rows, 2, &mut []).expect("usable rows");
    assert_eq!(result.outcome, Outcome::NoLaw);
    println!("Proven: no line through the public part alone holds on 10 days");
}
