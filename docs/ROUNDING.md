# Exact laws behind rounded values

A published percentage, rate or average is usually an exact value after rounding, so an exact law fails on almost every row. The `rounded` module makes the rounding part of the statement. It finds the law whose rounded results are the published ones, names the rows that disagree and proves whether another law could fit as well. When it cannot prove that, it says so. New in 0.5.0.

**It adds proof, not discovery.** In two runs on public tables the module found and proved 262 of 366 rules that publishers state for their own columns. RANSAC with the same tolerance found the same weights for every one of them. It cannot show that no other weights fit.

[Run it](#run-it) · [Use it](#use-it) · [Limits](#limits) · [Proofs](#why-the-answers-hold) · [Measurements](#what-was-measured) · [Study](ROUNDING-STUDY.md)

## Run it

```sh
cargo run --locked --offline -p soul-runtime --example census_change
```

```text
change = 100% * after / before - 100% on 11 of 12 rows
Proven: any other whole weight and constant fit at most 10
Albion disagrees: 616 to 800 is 29.87%, not -6.01%
Only [579] would give -6.01%
```

The [example](../core/examples/census_change.rs) contains the last twelve rows of a [Washington State table](https://data.wa.gov/d/tx5i-i2ja) with the population of its cities and towns in 2000 and 2010, copied unchanged. The published change is rounded to two decimals. Albion disagrees with the rule, and only a population of 579 would agree. The [Census Bureau counted 579](https://www2.census.gov/programs-surveys/popest/datasets/2010-2019/cities/totals/sub-est2019_53.csv). In the complete table the rule holds on 278 of 279 rows.

## Use it

```rust
use soul_runtime::robust::{Outcome, Row};
use soul_runtime::rounded::{infer, Family, Rounding};

fn main() {
    // Part, whole and the published share. 61.2% is 612 tenths of a percent.
    let rows = [(49, 80, 612), (3, 16, 188), (1, 3, 333), (2, 3, 667), (5, 9, 556), (7, 9, 700)]
        .map(|(part, whole, share)| Row { inputs: [part, whole, 0], output: share });
    // weight * part / whole, rounded to the nearest tenth of a percent
    let share = Family {
        inputs: 1,
        divided: true,
        constant: false,
        step: (1, 1),
        rounding: Rounding::Nearest,
    };
    let result = infer(share, &rows, 1, &mut [0; 12]).unwrap();
    let Outcome::Unique(fit) = result.outcome else {
        panic!("not proven: {:?}", result.outcome)
    };
    // The weight is 1000 tenths of a percent, and the row at index 5 disagrees.
    assert_eq!(fit.law.multiples[0], 1000);
    assert_eq!(fit.law.exceptions(&rows).next(), Some(Ok(5)));
}
```

**Units.** One unit is one step of the last published digit. Pass 61.2 with one decimal as the integer 612. Each column has its own unit, and the weight then relates those units.

| Field of `Family` | Meaning |
| --- | --- |
| `inputs` | One to three weighted inputs. A product of two columns can be passed as one input |
| `divided` | The next input after them divides the sum. It must not be zero, and at most three inputs take part in all |
| `constant` | Whether a constant is added after the division. It is a whole number of output units |
| `step` | Every weight is a whole multiple of this positive fraction |
| `rounding` | How the published values came from exact ones |

| `Rounding` | Use it when |
| --- | --- |
| `Nearest` | Only the output was rounded, to the nearest unit. A tie may go either way |
| `Down`, `Up` | Only the output was rounded, always in that direction |
| `TowardZero` | The digits after the last published one were cut off |
| `Everywhere` | The inputs were rounded as well, for example averages or amounts in thousands. It is not available for a divisor together with a constant |

`infer` also takes the rows, the largest number of rows that may disagree, and scratch space for two `i128` values per row. The outcomes are those of [exact laws with exceptions](EXCEPTIONS.md#use-it), and each statement is about the laws on the chosen step. With one unknown number the answer is always decided unless a number exceeds 128 bits.

**Choosing the step.** Without a step there is almost never a unique answer, because many nearby weights round to the same values. A law that is the only best one on a step is also the only best one on every whole multiple of that step that contains it. Nothing follows for other steps: 2/3 is coarser than 1/2 but allows weights that 1/2 does not. So try the finest step that matters to you, and a coarser one if the answer is `Ambiguous`. A finer step can always fit more rows, so ask for a clear gain before you accept more decimals.

To check a rule you already know, build a `rounded::Law` and call `exceptions`. That needs no search and no scratch space.

## Limits

- **A row that disagrees is not necessarily an error.** The output can be wrong, an input can be wrong, the value can be rounded twice or capped, or the rule may not apply to that row.
- **The rounding rule must be right.** A wrong one creates exceptions or hides the law, and the module cannot tell which rule was used.
- **Every row needs the same precision.** Tables that show more digits in some rows than in others were the most common obstacle in the data of both runs. With `Nearest`, a divisor and no constant there is a way out: pass the output of such a row in its own unit and multiply its divisor by ten for every missing digit. A share of 1/7 that was published as 14% among tenths of a percent becomes the output 14 with the divisor 70.
- **`Everywhere` is generous for short numbers.** A rounded 1 stands for anything from 0.5 to 1.5. With such inputs a law can hold on every row and mean nothing.
- **A proof is not a significance test.** If you try many combinations of columns, some unique best law can be accidental. Compare its exceptions with those you get after shuffling the output, and read what it says.
- **With two or more unknowns it can give up.** `Withheld` and `Incomplete` are normal results.

## Why the answers hold

**Setting.** The value before rounding is `v = (a1·x1 + .. + ak·xk) / w + c`. A row with the published integer `y` agrees under `Nearest` when `y - 1/2 <= v <= y + 1/2`. Every weight is a whole multiple `z` of the step `n/d`. Assume `w > 0`, otherwise change the signs of `w` and all inputs.

**1. A row is a pair of integer bounds.** Multiplying by `4dw` turns the condition into `low <= sum of 4n·z·x + 4d·c·w <= high` with integers `low` and `high`. A strict bound between integers moves by one. If the inputs were rounded too, both ends move outward by `2n·|z|` for every weight, and the ends of the output are taken at the corners of the box that the published numbers stand for. No division is needed to decide a row.

**2. One unknown is always decided.** Each row then accepts an interval of values of the unknown, all values, none, or, for a rounded input of zero, everything outside an interval around zero. Sorting the ends and passing over them once gives the value that most rows accept, whether it is the only one, and how many rows accept any other.

**3. Several unknowns.** Take disjoint groups with as many independent rows as there are unknowns. A law that satisfies a whole group has a weight in a range that Cramer's rule gives. If a value lies in the ranges of `m` of `r` groups, every law with that value has at least `r - m` exceptions.

*Proof.* The law fails a row in each of the other `r - m` groups, and the groups are disjoint. ∎

Values that enough groups allow are followed one by one, each as a problem with one unknown less. The others are skipped with their bound. If the best law has fewer exceptions than every bound and every other law compared, it is the only best one. If all bounds exceed the budget and nothing was found, no law on the step is within the budget. At most 64 values are followed at a time, and at most 512 problems with one unknown in all. Beyond that the answer is `Withheld` or `Incomplete`.

**4. What a unique answer identifies.** If a law on the step produced the rows and fewer than `n - rival_bound` of them were then altered in any way, it is the reported law. Its exceptions are the only smallest set of rows whose removal leaves rows that agree with a common law on the step.

The implementation is compared with exhaustive searches on small cases. It is not formally verified.

## What was measured

Two runs used 191 public tables that were new to the project. Tables, methods and conditions were fixed before any value was seen. [The full report](ROUNDING-STUDY.md) has every condition, the reasons for each miss and the limits.

| | First run | Second run |
| --- | ---: | ---: |
| Rules that publishers state for their own columns | 217 | 149 |
| **Found with the stated weights and proven** | 166 | 96 |
| Of these, rules that some rows break | 40 | 34 |
| Rows on which these laws hold without rounding | 13.5% | 20.0% |
| Shuffled answers that count | 0 of 636 | 0 of 390 |
| Answers on which an independent recheck disagrees | **19** | 0 |
| Same weights found by RANSAC | 166 of 166 | 96 of 96 |

**The first run missed its own condition that no recheck disagrees.** The program that ran the study departed from its written rule for choosing the step when nearly all rows of a column are zero. No proof of the module was wrong, but four rules were missed. The second run repeated the test with the corrected program on new tables, once. Every condition held.

**What was not found.** 51 and 53 rules. Most often the precision changes from row to row, the values are computed in another way than the description says, or the table has too few rows. Texas and New York City cut digits off in some tables, which looks like many exceptions until the rounding rule is changed.

**Exceptions have many causes.** Two are proven errors in their sources: the population of Albion above, and 7,222 births in a [Canadian county](https://data.novascotia.ca/d/r794-fttm) that should be 722. Others come from rounding twice, from caps, or from inputs that were rounded themselves.

**Scanning all columns proves meaningless laws too.** Among 126 sets of columns that no description states, 62 look accidental or trivial to a reader, although each law is proven. With two unknowns, 1.7% of the questions stayed undecided in both runs.

**Time.** A quotient took 1.7 and 1.2 ms on up to 10,000 rows, a percent change 7.3 and 3.4 ms. RANSAC took 15.4 and 11.5 ms per rule. All include a search over steps or for short weights, on a busy Apple M4 Pro.

## Sources

- The point that most intervals contain: K. Marzullo and S. Owicki, [Maintaining the time in a distributed system](https://doi.org/10.1145/800221.806730), 1983.
- Parameters that fit the most measurements within known bounds: L. Jaulin and E. Walter, [Guaranteed robust nonlinear minimax estimation](https://doi.org/10.1109/TAC.2002.804479), 2002.
- The same problem in computer vision: T.-J. Chin and D. Suter, [The maximum consensus problem](https://doi.org/10.1007/978-3-031-01818-3), 2017.
- Checking published averages against the counts behind them: N. Brown and J. Heathers, [The GRIM test](https://doi.org/10.1177/1948550616673876), 2016.
