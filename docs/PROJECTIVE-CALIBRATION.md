# Exact calibration grids under revision

This synthetic caller supplies a current list of sensor settings to a two-stage correction. The measurements exercise actual Rust evaluation code on those lists. The workload asks whether checking an affine segment pays after current-input validation, corrections, fallback, exact result checks and retained memory.

## Frozen workload

The caller acquires the laws `1/(2x)` and `1/x` from four observations per law. Their composition reduces to `2x` with an earlier pole at zero. The independent fixture oracle preserves that pole, normalizes the admitted denominator before checked multiplication, and preserves overflow at corrected extreme inputs. Each evaluator receives the same laws and current input arrays. Corrections leave endpoints unchanged. They can change an interior rational result or create a checked overflow before the final ratio.

The input generator and six evaluators were committed as `fe01131e2c51432478732fef306620a40507c082`. The timing protocol was committed as `4ca4162400953852d92d3d0d47de12c6e54167a1`. The release binary was built from that frozen source before collecting timings.

- **Once** supplies one affine grid.
- **Repeat** supplies 32 identical current lists.
- **Sparse** supplies 32 current lists, with eight adjacent changes and eight nonaffine lists. Each edited list holds for two requests before the original grid returns.
- **Revised** changes one interior point in 31 of 32 current lists. It includes three overflow cases per grid size.
- **Fresh** supplies 32 affine lists with new coordinates at every position after the first request.

For each evaluator a complete trial over all workloads compares 1,358,112 request rows, including 501 pole outcomes and 28 overflows. Repeated rows remain in that count. All evaluations and statuses are checked against both ordinary sequential evaluation and the independent fixture oracle.

## Reproduce

From a clean source checkout or extraction, use the Rust toolchain and Python with its standard library. `--memory` additionally uses the operating system's `time` executable on macOS or Linux.

```sh
cargo build --locked --offline --release -p soul-runtime --example projective_calibration_workload
python3 -IBS tools/measure_projective_calibration.py target/release/examples/projective_calibration_workload --trials 9 --memory > calibration-results.json
```

The hardware result below used an Apple M4 Pro, macOS 26.2 and Rust 1.97.1. Nine trials rotated evaluator order. The script retains raw individual measurements and min/max. Its total per lifetime includes evaluator setup, all visits, certificate refusals and fallbacks, equality checks against precomputed answers, and buffer teardown. Common law acquisition, synthetic input preparation and oracle preparation are outside that timed interval. The fixture reports the first two separately. This measures an in-process receiver with supplied input arrays. Network, disk, UI, energy and application latency remain unmeasured.

**Literal** runs both checked stages per row. **Compiled** uses the existing bounded composite and its prefix pole checks. **Segment** verifies each current list and attempts a segment certificate, with literal evaluation on refusal. **Delta** keeps one previous input and result per position and calls the compiled evaluator on changes. **Segment + delta** uses a certificate on the first batch, then the same exact delta strategy. **Formula + delta** is an intentionally strong specialization to this caller. It uses the known two-law simplification and the proven earlier pole, recognizes the fixture's two admitted denominators and preserves checked overflow. Its applicability is limited to this known program and denominator set.

## Results

Median total milliseconds at 8,192 points. Every column includes the same output comparison.

| Schedule | Literal | Compiled | Segment | Delta | Segment + delta | Formula + delta |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| once | 0.273 | 0.182 | 0.104 | 0.187 | 0.108 | 0.034 |
| repeat | 8.882 | 5.846 | 3.230 | 0.552 | 0.462 | 0.389 |
| sparse | 8.761 | 5.753 | 4.638 | 0.561 | 0.474 | 0.404 |
| revised | 8.830 | 5.770 | 8.861 | 0.659 | 0.554 | 0.471 |
| fresh | 8.924 | 5.818 | 3.224 | 6.021 | 5.831 | 1.120 |

Median segment time divided by compiled time across the tested grid sizes. A ratio below one favors the segment certificate for that comparison.

| Points | Once | Repeat | Sparse | Revised | Fresh |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 32 | 0.68 | 0.66 | 0.89 | 1.74 | 0.67 |
| 256 | 0.56 | 0.60 | 0.85 | 1.51 | 0.59 |
| 2,048 | 0.57 | 0.58 | 0.81 | 1.53 | 0.57 |
| 8,192 | 0.57 | 0.55 | 0.81 | 1.54 | 0.55 |

The observed crossover against general compiled recomputation lies between the sparse panel with 8/32 certificate refusals and the revised panel with 31/32 refusals, at every tested size. These are two measured panels, with no estimate of a universal refusal threshold. The fresh panel changes almost every evidence value yet remains affine. It admits 32/32 certificates and stays favorable against compiled recomputation. Thus revision count alone gives insufficient information about certificate value.

At 8,192 points on the sparse panel, total segment input scan and proof construction took median 230.041 µs and 0.836 µs across 32 requests. The separate output equality check took 229.500 µs. Segment receiver setup and teardown took 0.292 µs and 0.792 µs. This panel's total segment duration ranged from 4.618 to 4.884 ms. Compiled recomputation ranged from 5.734 to 6.155 ms. The exact delta receiver reused 253,944 of 262,144 result positions. Its per-position validation and evaluation remain combined in the timed delta loop so that the implementation needs only one update pass on a changed list.

At that size, the Literal, Compiled and Segment receivers allocate 393,216 bytes of result capacity. The three delta receivers allocate 655,360 bytes for the result buffer and retained prior raw inputs. A separate process-level peak-resident measurement on the same sparse case was 22.95–23.23 MB across evaluators, including common input arrays, the grader and process runtime. The common live capacities were 8,388,608 input bytes and 12,582,912 expected-result bytes in that process. Law acquisition took 3.166 µs and synthetic input generation 614.458 µs on the 8,192-point sparse run sampled before its trials.

The specialized conventional receiver won every measured median. That is an unfavorable result for adding a segment route to this caller as an optimization. Exact delta reuse is useful on repeated or locally corrected requests. Broad use of a checked segment would need workload evidence from programs whose coefficients or admissible inputs rule out this cheap specialization.
