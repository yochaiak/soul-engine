# Exact laws with exceptions

`polynomial::Learner` refuses a law as soon as one row contradicts it. The `robust` module accepts a limited number of rows that disagree. It finds the exact law, names those rows and proves whether another law could fit as well. When it cannot prove that, it says so.

**It adds proof more than discovery.** On 144 public tables, RANSAC with an exact refit found the same law in 97.7% of the cases that the module proved, and it was about five times faster. It cannot show that its answer is the only one, or that no law exists.

[Run it](#run-it) · [Use it](#use-it) · [Limits](#limits) · [Proofs](#why-the-answers-hold) · [Measurements](#what-was-measured)

## Run it

```sh
cargo run --locked --offline -p soul-runtime --example debt_to_the_penny
```

```text
total = public + intragovernmental on 11 of 12 days
Proven: any other such rule holds on at most 9 days
2011-02-01 disagrees: the total is 3 cents below its parts
Proven: no line through the public part alone holds on 10 days
```

The [example](../core/examples/debt_to_the_penny.rs) contains twelve consecutive publication days of the U.S. Treasury's [Debt to the Penny](https://fiscaldata.treasury.gov/datasets/debt-to-the-penny/), copied unchanged. In the complete file retrieved on 23 December 2026, both parts are published for 5,501 days. They add up to the total on 5,500 of them, and 1 February 2011 is the one that disagrees.

## Use it

```rust
use soul_runtime::robust::{infer, Family, Outcome, Row};

fn main() {
    let rows = [(1, 5), (2, 8), (3, 11), (4, 41), (5, 17), (6, 20), (7, 23)]
        .map(|(x, y)| Row::single(x, y));
    let line = Family::Polynomial { degree: 1 };
    let result = infer(line, &rows, 1, &mut []).unwrap();
    let Outcome::Unique(fit) = result.outcome else {
        panic!("not proven: {:?}", result.outcome)
    };
    // y = (2 + 3x) / 1, and the row at index 3 disagrees.
    assert_eq!(fit.law.coefficients(), Ok(([2, 3, 0, 0], 1)));
    assert_eq!(fit.law.exceptions(&rows).next(), Some(Ok(3)));
}
```

| Argument of `infer` | Meaning |
| --- | --- |
| `family` | `Polynomial { degree }` up to degree 2 in one input, or `Affine { inputs }` for a weighted sum of one to three inputs plus a constant |
| `rows` | All rows at once, as integers. Convert decimals to whole units first, for example dollars to cents, and do not round |
| `budget` | The largest number of rows that may disagree |
| `scratch` | Optional space, one `u32` per row. With it the module can decide many tables in which most rows share an input value, and `rival_bound` can be stronger. An empty slice never makes an answer wrong, but it can leave one undecided |

Every outcome states what is proven about these rows and this family.

| Outcome | What is proven |
| --- | --- |
| `Unique` | No other law has as few exceptions. Any other law agrees with at most `rival_bound` rows |
| `Ambiguous` | Two different laws have equally many exceptions. If `maximal` is true, no law has fewer |
| `Unsupported` | This is the only best law. Its agreeing rows have just enough distinct inputs to determine it, so none is left to test it |
| `NoLaw` | Every law in the family has more exceptions than the budget |
| `Withheld` | Nothing about uniqueness. The law shown is within the budget |
| `Incomplete` | Nothing. No law was found, and one may exist |

`Refusal` means that the input could not be used: too few rows, an input that is constant or depends on the others, a value out of range, or a result beyond 128 bits.

To check a rule you already know, build it with `Law::given` and pass it to `certify`. You get its exceptions and the same bound on every other law. `interpolate` returns the law through chosen rows, so another search method can use the same arithmetic and the same certificate.

## Limits

- **Rounded values need the other module.** If a column holds a percentage or a tax rounded to cents, the exact law fails on most rows. The usual answer here is `NoLaw`, which is correct but not useful. [Exact laws behind rounded values](ROUNDING.md) handles such columns.
- **A row that disagrees is not necessarily an error.** The output can be wrong, an input can be wrong, or the rule may not apply to that row. The module cannot tell these apart.
- **It can give up.** `Withheld` and `Incomplete` are normal results, most often when nearly all rows share the same few input values. Always pass scratch space if you can. A larger budget gives up more often and takes longer.
- **The proof covers only the rows supplied.** It does not promise that the next row follows the law.
- **A proof is not a significance test.** If you try many combinations of columns, some unique best law can be accidental. Compare `agreement` with `rival_bound`: a difference of a few rows is weak evidence.
- **You choose the family and the columns.** Products of columns, more than three inputs and laws that differ between groups of rows are outside.

## Why the answers hold

The thresholds below are known mathematics. The module combines them in one integer procedure that also reports ties, absence and failure.

**Setting.** A row has a list of `p` integer features and an integer output `y`. The features are `(1, x, .., x^d)` for a polynomial, so `p = d + 1`, and `(1, x1, .., xk)` for a weighted sum, so `p = k + 1`. A law is a list `q` of `p` rational coefficients. It agrees with a row when `q·f = y`. The other rows are its exceptions. A **determining group** is a set of `p` rows with linearly independent features. Exactly one law passes through it, so two different laws never agree with a whole determining group.

**1. Finding the law and missing none.** Take disjoint blocks of `w >= p` rows in which every `p` rows form a determining group. Examine every law through `p` rows of a block. A law that was not examined then has at least `C` exceptions, where `C` is the sum of `w - p + 1` over the blocks.

*Proof.* A law that agrees with `p` rows of a block is the law through those rows, so it was examined. An unexamined law agrees with at most `p - 1` rows of each block and contradicts the other `w - p + 1`. The blocks are disjoint, so these exceptions add up. ∎

If the best examined law has fewer than `C` exceptions and no other examined law has as few, it is the only best law. If every examined law exceeds the budget and `C` does too, no law is within the budget. With one input, distinct values and `n` rows, this decides every budget up to `(n - p) / 2`, unless numbers exceed 128 bits.

**2. How well any other law can do.** Let `q` agree with the rows `S` and have exceptions `E`. Any other law agrees with at most `h(S) + m(E)` rows. Here `h(S)` is the size of the largest part of `S` without a determining group, and `m(E)` is the largest number of rows in `E` that one law satisfies.

*Proof.* On a row that satisfies both `q` and another law `q'`, `(q' - q)·f = 0` with `q' - q` not zero. The common rows in `S` therefore contain no determining group and number at most `h(S)`. In `E` the other law satisfies at most `m(E)` rows. ∎

- With one input, `h(S)` is the sum of the `d` largest numbers of rows in `S` that share an input value. If all inputs differ, `h(S)` is at most `d`. A law that agrees with `A` of `n` rows is then unique once `2A - n >= d + 1`, the unique-decoding condition of Reed-Solomon codes.
- With several inputs, `t` disjoint determining groups in `S` give `h(S) <= |S| - t`, because each group must lose a row.
- `m(E)` is at most the number of exceptions. Small sets of exceptions are examined completely.

Suppose a law of this family generated the rows and fewer than `n - rival_bound` of them were then altered. That law still agrees with more than `rival_bound` rows, and only the reported law does. They are the same law.

**3. The exceptions are the smallest repair.** If `q` is the only best law, its exceptions are the only smallest set of rows whose removal leaves rows that satisfy a common law.

*Proof.* Suppose removing `R`, no larger than `E`, leaves rows that satisfy `q'`. The exceptions of `q'` lie in `R`, so `q'` agrees with at least as many rows as `q`, and `q' = q`. Then `E` lies in `R` and is at least as large, so they are equal. ∎

**4. Proving absence quickly.** If `c` disjoint sets of rows each satisfy no common law, every law has at least `c` exceptions, one in each set. An exact learner that restarts whenever a row contradicts it finds such sets in one pass.

**5. Large numbers.** Whether a law through given rows agrees with another row depends on one integer being zero. That integer is computed from the row values by additions, subtractions and multiplications. If it is not zero modulo 2¹²⁸, it is not zero, whatever its true size. Disagreement can therefore be proven with wrapping arithmetic. Agreement is accepted only from checked 128-bit integers. A law that cannot be checked counts as undecided and never as absent. A law with small coefficients can pass through rows whose determinants are too large. Its coefficients are then recovered from their values modulo 2¹²⁸ and accepted only if checked integers confirm every row of the group.

**6. When most rows share an input.** Few determining groups exist then, but smaller groups already fix much. Let `G` be a set of rows with independent features. It contradicts a row if no law through `G` agrees with that row although its features depend on those of `G`. Let `G` contradict `f` rows, and let `B1, .., Br` be disjoint sets of further rows that each extend `G` to `s` independent rows. A law through `G` either satisfies one of these sets completely, and is then bounded by the laws through `G` and that set, or it has at least `f + r` exceptions.

*Proof.* If it satisfies no set completely, it fails a row in each of the `r` disjoint sets and all `f` contradicted rows, which are in none of the sets. ∎

Starting with an empty `G` and growing it step by step covers all laws. This stage needs the scratch space and runs only if the first sweep did not decide.

The implementation is tested against an exhaustive search on small cases. It is not formally verified.

## What was measured

**Data.** 144 public tables that were not made for this test: 69 of the most viewed numeric tables in a public open-data catalog, 62 more whose column descriptions state a sum or a difference, 10 genome annotation tables and 3 others. The rules for choosing tables, the methods and the measures were fixed before any of these tables was scored. The first 10,000 rows of each table were used.

**Version.** These figures are from the module as released in 0.4.0, without point 6 and the recovery of large numbers in point 5. What both changed is stated under "Where it fell short".

**Task.** Each case is one target column with a choice of inputs. At most one row in eight may disagree. There were 674,337 cases.

| Result | Count |
| --- | ---: |
| Cases with a proof that no law is within the budget | 583,769 (86.6%) |
| Different relations certified, constants not counted | 412 |
| of these, without exceptions | 192 |
| of these, with exceptions | 220 |
| Relations certified after shuffling the target column, three runs | 1, 1 and 3 |

Of the 220 relations with exceptions, 77 only say that two columns are mostly equal, and 80 have more than 5% exceptions. Of the 60 most viewed tables that could be used, 29 contain at least one relation.

The column descriptions stated 111 rules. The module found 96 of them exactly as stated, 18 of those although some rows break them. For three rules it found a different law, which holds on every row: the column to subtract is already stored as zero or negative almost everywhere. Six had no law within the budget, four of them because of rounding. Six could not be tested.

**Other methods on the same rows.** These are the 15,681 cases where the module proved a unique law that is not a constant.

| Method | Same law, 6,712 cases without exceptions | Same law, 8,969 cases with exceptions | Mean time per case |
| --- | ---: | ---: | ---: |
| `robust::infer` | reference | reference | 873 µs |
| RANSAC, exact refit | 97.7% | 97.7% | 169 µs |
| Trimmed least squares, rounded to simple fractions | 97.3% | 88.4% | 1,935 µs |
| Least squares, rounded to simple fractions | 97.3% | 50.2% | 1,118 µs |

None of them can prove its answer, and none found a better law in these cases. Most laws that RANSAC missed are weakly supported: 326 of 363 beat their closest rival by fewer than ten rows. Times come from a busy Apple M4 Pro, so compare them with each other and not with another machine. The least-squares methods ran on fewer cases.

**Where it fell short.** The module of 0.4.0 gave up in 54 cases where another method had an answer. In 11,672 cases it named a law without a proof, 9,412 of them constants. With both additions all 54 are decided and only 110 laws without a proof remain, for about 1.5 times the computing time. On 129 tables that were not used to build that stage, `Withheld` and `Incomplete` together fell from 13,874 to 895 of 510,714 cases, and no earlier proof changed. On 56 tables of a [later run](ROUNDING-STUDY.md) they fell from 2,763 to 18 of 266,521, again without a changed proof and for 1.1 times the computing time.

The budget matters. These figures are again from 0.4.0:

| Rows that may disagree | Relations | `Incomplete` | Time in the module |
| --- | ---: | ---: | ---: |
| 1 in 100 | 281 | 50 | 43 s |
| 1 in 8 | 412 | 1,533 | 348 s |
| 1 in 4 | 490 | 58,031 | 17,373 s |

**Later rows.** Relations found in the first 10,000 rows were tested on up to 10,000 later ones. Those without exceptions failed on 1.3% of the later rows, and those with exceptions on 5.6%.

**Checks.** A separate program recomputed 691,813 small decisions by trying every subset of rows. Another recomputed 4,825 laws and their exceptions from the original files. Neither found a disagreement.

The stage of point 6 was compared with an exhaustive search on 105,000 further small tables in which most rows share inputs, each with every budget below `n - p`. On the 129 real tables, a second method written in another language confirmed all 13,639 answers that are newly proven. An early version of this stage had an error that could report a false `Unique`. The exhaustive search found it before anything was published.

The table list and the scoring programs are not public yet, so these figures cannot be repeated from this repository alone. The tables come mostly from U.S. agencies, and 62 were chosen only because their descriptions state a rule. How often laws appear in them says nothing about tables in general.

## Sources

- Unique decoding: S. Gao, [A new algorithm for decoding Reed-Solomon codes](https://www.math.clemson.edu/~sgao/papers/RS.pdf), 2003.
- Interpolation with wrong values: M. Comer, E. Kaltofen and C. Pernet, [Sparse polynomial interpolation and Berlekamp/Massey algorithms that correct outlier errors in input values](https://doi.org/10.1145/2442829.2442852), 2012.
- Exact fits in robust regression: P. Rousseeuw and A. Leroy, [Robust Regression and Outlier Detection](https://doi.org/10.1002/0471725382), 1987.
- Fractions from their residues: P. Wang, M. Guy and J. Davenport, [P-adic reconstruction of rational numbers](https://doi.org/10.1145/1089292.1089293), 1982.
- RANSAC: M. Fischler and R. Bolles, [Random sample consensus](https://doi.org/10.1145/358669.358692), 1981.
