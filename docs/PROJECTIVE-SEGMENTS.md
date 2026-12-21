# Verify an exact segment of projective inputs

Use `ProjectiveSegmentPlan` when the current request supplies a finite arithmetic progression of raw rational inputs. The numerator and denominator advance by fixed integer steps, and each raw denominator must be positive. The fractions need not be reduced. The constructor can accept compact endpoints or check the current points one by one.

~~~sh
cargo run -p soul-runtime --example projective_segment --locked --offline
~~~

The example learns the reciprocal rule from four exact observations and applies that rule twice. On the affine grid it returns each original value except zero, where the first reciprocal has a pole.

~~~text
Certified grid [Ok((-2, 1)), Ok((-1, 1)), Err(Pole), Ok((1, 1)), Ok((2, 1))]
Literal changed inputs [Ok((-2, 1)), Ok((-1, 1)), Ok((9, 1)), Ok((1, 1)), Ok((2, 1))]
~~~

A request that supplies both endpoints and a count is supplying the entire affine input description. Use `ProjectiveSegment::from_points` if the current input is already a list. An unchanged endpoint leaves a changed interior point possible. In the second run the example keeps both endpoints and changes the central point to nine. The input scan declines the segment and the program evaluates the current points in order.

`ProjectiveSegmentPlan::compile` checks bounded signed arithmetic for all prefix products and sums. It records earlier poles, including poles that disappear from the final composed ratio. If the plan declines, preserve each result by calling `ProjectiveProgram::evaluate_rational` on the corresponding current point. Declining a plan establishes no domain error for a specific input.

The proof applies only to the ordered program and current affine request supplied to the compiler. Rebuild the plan when either changes. Benchmark plan creation, execution and verification on the actual sequence of requests. A streaming consumer still has to check every separately delivered result.

The [optional WebAssembly example](../examples/projective-segment/README.md) exposes a separately instantiated program to browser or Node JavaScript. It learns each stage from current observations and preserves full-width rational outputs.

The [revision-prone calibration study](PROJECTIVE-CALIBRATION.md) compares segment checking with compiled recomputation and equally informed cache and formula baselines.
