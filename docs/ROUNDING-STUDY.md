# Exact laws behind rounded values: two runs on public tables

Do the rules that publishers state for their own percentages, rates and averages really hold after rounding, and can the [`rounded`](ROUNDING.md) module prove them? Two runs on 24 December 2026 tested this on 191 public tables, none of them used while the module was built.

- **The first run missed a condition that it had set itself.** Independent rechecks disagreed with the study program. The cause was an error in that program, not in the module.
- **The second run repeated the test with the corrected program on new tables. Every condition held.**
- **The gain is proof, not discovery.** RANSAC with the same tolerance found the same weights for every rule that the module proved, in both runs. It cannot show that no other weights fit.

## Both runs side by side

The module received the form of a rule and its columns, and had to find the weights. A rule counts as found if the module proves exactly the stated weights to be the only best ones on their decimal step, and if shuffled outputs would break the rule far more often. A percentage may be stored as a fraction, so weight 1 also counts for a stated 100. This was fixed in advance and applies to 21 of the 166 and 15 of the 96 rules found. At most one row in eight may disagree.

| | First run, as scored | First run, program corrected | **Second run** |
| --- | ---: | ---: | ---: |
| Tables with stated rules | 92 | 92 | **61** |
| Stated rules | 217 | 217 | **149** |
| Rules that could be tested | 212 | 212 | **130** |
| **Rules found and proven** | 166 (76%) | 170 (78%) | **96 (64%)** |
| Share of the testable rules | 78% | 80% | **74%** |
| Rules that hold although some rows break them | 40 | 40 | **34** |
| Rows on which these laws hold without rounding | 13.5% | 17.7% | **20.0%** |
| Shuffled answers that count | 0 of 636 | 0 of 636 | **0 of 390** |
| **Answers on which a recheck disagrees** | **19** | 0 | **0** |
| Questions with one unknown, undecided | 0 of 480,271 | 0 of 480,271 | **0 of 301,131** |
| Questions with two unknowns, undecided | 1.7% of 489,024 | 1.7% | **1.7% of 310,884** |
| Same weights found by RANSAC | 166 of 166 | 170 of 170 | **96 of 96** |

The first run also scanned 38 further tables that state no rule. The share of rules found is lower in the second run mainly because 19 of its rules could not be tested, 12 of them in tables with fewer than 20 rows.

## The condition that failed, and the second run

**What happened.** Without a decimal step there is almost never a unique answer, so the study program tries steps from 10^6 to 10^-6 and takes the best by a written rule. In tables where nearly all rows are zero, every weight fits on a coarse step. The program could stop there, although its rule says that it must go on. The module had answered each single question correctly.

**How it was found.** The protocol required that no independent recheck disagrees. A separate checker applied the written rule and found four cases in its sample. A complete recheck then found 19. So the first run failed its own condition, and no pull request was opened. The error had hidden four rules and changed 41 of 480,271 answers in the scan. No proof was wrong.

**What was done.** The program was made to follow its written rule. A correction that is tested on the same tables proves little, so a second run was fixed in advance: new tables, the same conditions, a list of what counts as failure, and one single scoring.

| Condition, the same in both runs | First run | Second run |
| --- | --- | --- |
| At least half of the stated rules are found, from at least 8 publishers | 76%, 16 publishers | 64%, 23 publishers |
| No recheck disagrees, no other method refutes a proof, no earlier proof changes | **Failed**: 4 disagreements in the planned recheck | Held: 0 in all eight rechecks |
| No shuffled rule counts, and shuffled scans show at most 1% of the relations | Held: 0 | Held: 0 |
| With one unknown, every question is decided | Held | Held |
| RANSAC has the same weights for at least 90% of the rules | Held: 100% | Held: 100% |
| `robust` leaves at most a tenth as many cases undecided as in 0.4.0 | Held as defined: 13,874 to 895 | Held: 2,763 to 18 |

The last condition counts `Withheld` and `Incomplete`. If ties without a proof that nothing fits better are counted as well, the first run leaves 10.5% open instead of 6.5% and would have missed it. The second leaves 0.7% either way.

## What an exception can tell

- **Two exceptions are proven errors in their sources.** A [Washington State table](https://data.wa.gov/d/tx5i-i2ja) gives Albion 800 people in 2010, and the rest of its row and the Census Bureau give 579. A [Nova Scotia table](https://data.novascotia.ca/d/r794-fttm) gives Cape Breton 7,222 births in 2020 and a rate of 7.2 per 1,000 people. The deaths and the difference in the same row give 722 births, and 722 makes the rate right.
- **Most exceptions are not shown to be errors.** Some percentages stop at 95%, some are rounded twice, and some come from inputs that were rounded themselves.
- **A law can hold in the first rows and fail later.** In a [New York City table](https://data.cityofnewyork.us/d/9ck6-2jew) 13 of the first 10,000 rows break a rule, and 1,550 of the next 10,000. Over both runs, 1.2% and 1.7% of the later rows disagree.
- **A law can correct a description.** In a [Colombian table](https://www.datos.gov.co/d/dgnf-6h7v) the published factor follows the described formula without its multiplier, on all 43 rows.

## What was not found

51 rules in the first run and 53 in the second. The reasons were worked out after scoring and are the author's reading of the data.

| Reason | First run | Second run |
| --- | ---: | ---: |
| Could not be tested, for example fewer than 20 rows | 5 | 19 |
| Precision changes from row to row | 13 | 9 |
| Computed in another way than described, or misread | 16 | 7 |
| Digits cut off instead of rounded | 2 | 3 |
| Values capped, placeholders, changing units or rounded inputs | 8 | 8 |
| Too few informative rows, or too many exceptions to count | 3 | 5 |
| Error of the study program | 4 | 0 |
| Contradictory or unexplained | 0 | 2 |

**Precision that changes from row to row is the most common obstacle in the data.** The module gives a whole column one unit. If a table writes 7.2 in one row and 13.08 in the next, the first row looks wrong. [A way out for quotients](ROUNDING.md#limits) exists.

**The rounding rule matters.** Texas cuts percentages off. With `Nearest` half of the rows disagree. After the first run the module was given `TowardZero` and proved the rule on all 9,972 rows of a Texas table. In the second run two more Texas rules failed in the same way, as expected before scoring.

## What a scan finds

The study also compared every numeric column with all choices of one or two others. In the two runs, 304 and 188 laws hold only with rounding, and none in the shuffled tables. They use 187 and 122 different sets of columns, of which 118 and 65 belong to stated rules. Of the other 69 and 57 sets, **37 and 25 look accidental or trivial to a reader, although each law is proven.** Shuffling does not catch these. A person has to read them.

Here RANSAC does not have all of them: 239 of 249 and 130 of 132 with one unknown, 38 of 55 and 46 of 56 with two. The comparison starts from the laws of the module, so it does not show how many laws RANSAC alone would report.

## Compared with a simple check

Someone who already knows a rule can recompute it. With exact arithmetic and a tolerance of half a unit, that names the same rows as the module for the 203 laws whose inputs are exact numbers. Floating point adds 286 and 166 false alarms. For the 42 and 17 laws whose inputs were rounded as well, recomputing flags 35,807 and 7,046 more rows. The check needs the weights and says nothing about others.

## Time and memory

| Median per question, up to 10,000 rows | First run | Second run |
| --- | ---: | ---: |
| Quotient | 1.7 ms | 1.2 ms |
| Percent change | 7.3 ms | 3.4 ms |
| RANSAC | 15.4 ms | 11.5 ms |
| Weighted median | 3.5 ms | 2.4 ms |

All include the search over steps or for short weights. The computer, an Apple M4 Pro, was busy with other work, with load averages of 62 to 74 and 31 to 34. The module allocates nothing. The largest process of the study used 55 MB.

`robust` needs 1.5 times the computing time of 0.4.0 in the first run and 1.1 times in the second for deciding more cases.

## How the tables were chosen

All come from the public Socrata catalog of open data. The first run took stated rules from its 2,000 most viewed tables, the second from the next 2,000. A text filter and then the author read names and descriptions, not values. 41 and 42 of the rules have no description and were read from the column names, for example `murder_per_100_000_people`. In the second run every table with a usable rule was taken: 61 of 266 that were read. Tables of earlier studies, other editions of them, lists of people and payroll tables were left out.

Tables, rounding rules, programs and conditions were fixed before any value was seen. The first 10,000 rows of a table were analysed.

## How the answers were checked

- Separate programs in another language read the original files again. They recounted 33,746 and 22,749 laws and proved every answer with one unknown again.
- For two unknowns a sample was proved again. In 180 and 63 cases the second method was too weak to decide. None disagreed.
- Every newly proven answer of `robust` was confirmed by a different search: 13,639 and 2,803.
- 2,340,086 small decisions were compared with a search through all laws in a wide box.

## Limits of these studies

- The tables were chosen because they state a rule. They say nothing about how common such rules are.
- The same author wrote the module, the study and the checkers, and nobody else has repeated it. The checkers share no code with the module.
- The table list, the programs and the complete results are in a private research repository. The figures cannot be repeated from this repository alone.
- Whether named exceptions help people who work with data has not been tested.
