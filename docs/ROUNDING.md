# Exact laws behind rounded values

A published percentage, rate or average is usually an exact value after rounding, so an exact law fails on almost every row. The `rounded` module makes the rounding part of the statement. It finds the law whose rounded results are the published ones, names the rows that disagree and proves whether another law could fit as well. When it cannot prove that, it says so. The module is planned for 0.5.0 and is not in a release yet.

**It adds proof, not discovery.** In a study of 217 rules that publishers state for their own columns, RANSAC with the same tolerance found the same weights for every rule that the module acquired. It cannot show that no other weights fit.

[Run it](#run-it) · [Use it](#use-it) · [Limits](#limits) · [Proofs](#why-the-answers-hold) · [Measurements](#what-was-measured)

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

**Choosing the step.** Without a step there is almost never a unique answer, because many nearby weights round to the same values. A law that is the only best one on a step is also the only best one on every coarser step that contains it. Nothing follows for finer steps. So try the finest step that matters to you, and a coarser one if the answer is `Ambiguous`. A finer step can always fit more rows, so ask for a clear gain before you accept more decimals.

To check a rule you already know, build a `rounded::Law` and call `exceptions`. That needs no search and no scratch space.

## Limits

- **A row that disagrees is not necessarily an error.** The output can be wrong, an input can be wrong, the value can be rounded twice or capped, or the rule may not apply to that row.
- **The rounding rule must be right.** A wrong one creates exceptions or hides the law, and the module cannot tell which rule was used.
- **Every row needs the same precision.** Tables that show more digits in some rows than in others were the most common obstacle in the study. With `Nearest`, a divisor and no constant there is a way out: pass the output of such a row in its own unit and multiply its divisor by ten for every missing digit. A share of 1/7 that was published as 14% among tenths of a percent becomes the output 14 with the divisor 70.
- **`Everywhere` is generous for short numbers.** A rounded 1 stands for anything from 0.5 to 1.5. With such inputs a law can hold on every row and mean nothing.
- **A proof is not a significance test.** If you try many combinations of columns, some unique best law can be accidental. Compare its exceptions with those you get after shuffling the output, and read what it says.
- **With two or more unknowns it can give up.** `Withheld` and `Incomplete` are normal results.

## Why the answers hold

**Setting.** The value before rounding is `v = (a1·x1 + .. + ak·xk) / w + c`. A row with the published integer `y` agrees under `Nearest` when `y - 1/2 <= v <= y + 1/2`. Every weight is a whole multiple `z` of the step `n/d`. Assume `w > 0`, otherwise change the signs of `w` and all inputs.

**1. A row is a pair of integer bounds.** Multiplying by `4dw` turns the condition into `low <= sum of 4n·z·x + 4d·c·w <= high` with integers `low` and `high`. A strict bound between integers moves by one. If the inputs were rounded too, both ends move outward by `2n·|z|` for every weight, and the ends of the output are taken at the corners of the box that the published numbers stand for. No division is needed to decide a row.

**2. One unknown is always decided.** Each row then accepts an interval of values of the unknown, all values, none, or, for a rounded input of zero, everything outside an interval around zero. Sorting the ends and passing over them once gives the value that most rows accept, whether it is the only one, and how many rows accept any other.

**3. Several unknowns.** Take disjoint groups with as many independent rows as there are unknowns. A law that satisfies a whole group has a weight in a range that Cramer's rule gives. If a value lies in the ranges of `m` of `r` groups, every law with that value has at least `r - m` exceptions.

*Proof.* The law fails a row in each of the other `r - m` groups, and the groups are disjoint. ∎

Values that enough groups allow are followed one by one, each as a problem with one unknown less. The others are skipped with their bound. If the best law has fewer exceptions than every bound and every other law compared, it is the only best one. If all bounds exceed the budget and nothing was found, no law on the step is within the budget. At most 64 values and 512 smaller problems are followed. Beyond that the answer is `Withheld` or `Incomplete`.

**4. What a unique answer identifies.** If a law on the step produced the rows and fewer than `n - rival_bound` of them were then altered in any way, it is the reported law. Its exceptions are the only smallest set of rows whose removal leaves rows that agree with a common law on the step.

The implementation is compared with exhaustive searches on small cases. It is not formally verified.

## What was measured

**Data.** 130 public tables that were not used before, 92 of them because their descriptions or column names state a quotient, a product, a rounded difference or a mean. They state 217 rules. The tables, the methods and the measures were fixed before any value was seen. The first 10,000 rows of each table were used, and one row in eight may disagree.

**One condition set in advance was not met.** The program that ran the study departed from its own written rule for choosing the step when nearly all rows of a column are zero. Independent rechecks found it. No proof of the module was wrong, but some rules were missed. The figures below are those of the original run. With the written rule, 170 rules are found instead of 166.

| Result for 217 stated rules | Rules |
| --- | ---: |
| Found with the stated weights and proven unique, no exceptions | 126 |
| The same, with exceptions | 40 |
| The stated rule itself breaks more than one row in eight | 36 |
| Right weights, too few rows to say more than chance | 5 |
| Missed because of the program error, or not identifiable | 5 |
| Could not be tested | 5 |

Without rounding, the 166 laws would hold on only 13.5% of the rows. With shuffled outputs, none of 636 answers had enough support to count.

**Exceptions have many causes.** In one table of Texas hotel taxes, 29 of 30 exceptions disappear if the share is rounded to four decimals first and then to two. CDC vaccination shares stop at 95%. In a hospital table all 1,718 exceptions came from treating weekly averages as exact counts.

**Other methods with the same tolerance.** RANSAC and a weighted median both found the same weights for all 166 rules. Including the search for short decimal weights, RANSAC took 15.4 ms per rule and the median 3.5 ms. The module took 1.7 ms for a quotient, 4.5 ms for a sum and 7.3 ms for a percent change.

**Recomputing a known rule.** Someone who already knows the rule can simply recompute it. If the inputs are exact numbers, exact arithmetic with a tolerance of half a unit names the same rows as the module. Floating point, or a fixed rule for ties, adds 191 to 286 false alarms in 124 rules. If the inputs were rounded as well, recomputing flags 35,807 more rows in 42 rules.

**Scanning all columns.** Among 480,271 questions with one unknown the module found 249 laws that hold only with rounding, and none in three shuffled runs. With two unknowns it found 55 more, and 1.7% of 489,024 questions stayed undecided. Together these laws use 187 sets of columns, of which 118 belong to stated rules. Of the other 69, 37 look accidental or trivial to a reader, although each is proven. For example, 18 divide by a column of zeros and ones.

**Checks.** A separate program in another language recomputed 2,340,086 small decisions by comparing every law in a wide box. Others recounted the reported laws from the original files and rechecked every answer with one unknown. Apart from the error described above, there was no disagreement.

The table list and the scoring programs are not public yet, so these figures cannot be repeated from this repository alone. The tables come mostly from U.S. agencies. How often such rules appear in them says nothing about tables in general.

## Sources

- The point that most intervals contain: K. Marzullo and S. Owicki, [Maintaining the time in a distributed system](https://doi.org/10.1145/800221.806730), 1983.
- Parameters that fit the most measurements within known bounds: L. Jaulin and E. Walter, [Guaranteed robust nonlinear minimax estimation](https://doi.org/10.1109/TAC.2002.804479), 2002.
- The same problem in computer vision: T.-J. Chin and D. Suter, [The maximum consensus problem](https://doi.org/10.1007/978-3-031-01818-3), 2017.
- Checking published averages against the counts behind them: N. Brown and J. Heathers, [The GRIM test](https://doi.org/10.1177/1948550616673876), 2016.
