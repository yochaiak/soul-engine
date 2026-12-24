# soul-runtime

This Rust library implements bounded exact replay, inference from integer pairs, verified key discovery and controlled transfer of interaction orders. It is `no_std`, forbids unsafe Rust and uses no allocator, operating-system interface, network, model or third-party crate. Its caller supplies all observations.

Run from the workspace root with a local Rust toolchain.

```sh
cargo test --locked --offline -p soul-runtime
cargo build --locked --offline --release -p soul-cli
target/release/soul affine -2 8 < examples/affine.txt
target/release/soul discover 1 -2 < examples/quadratic.txt
target/release/soul relate < examples/keys.tsv
```

Use [the Rust API and command guide](../docs/API.md) for integration. The executable belongs to the separate CLI package. [WebAssembly](../contracts/wasm-1.md) exposes only the transfer calls.

## Exact inference

**Bounded replay.** `Context` and `Scope` accept up to sixteen ordered events. Each event drives two WEAK contacts. `Readout` exposes fixed-scale integer spins and a checked energy ledger. The [derivation](../docs/SOUL-RUNTIME.md) gives the contact rule and the reason these particular profiles need no rounding.

**Affine inference.** `affine::Moments` stores a count, sums of X and Y, their second moments and the cross moment. `push` commits an entire pair or refuses it. `from_sums` accepts externally established aggregates. Provenance and complete coverage remain the caller's responsibility.

For an exact paired population with `n ≥ 3`, write `D = n·Σx² − (Σx)²`, `C = n·Σxy − Σx·Σy` and `E = n·Σy² − (Σy)²`. When `D > 0`, all points lie on a line exactly when `D·E = C²`. Its slope is `C/D` and intercept is `(Σy − (C/D)·Σx)/n`. The implementation compares reduced ratios to avoid overflowing a covariance product. Checked signed 128-bit operations refuse intermediate overflow. `Law::evaluate` returns a reduced rational. `Law::matches` checks another observed pair. The test suite compares 2,197 three-point cases with direct pairwise cross products.

**Degree discovery.** `polynomial::Learner` derives a constant, line or quadratic from up to three distinct anchors using exact divided differences. A fourth distinct input must agree before `infer` returns a certified equation. Repeated matching observations add no independent witness. A rejected observation leaves the accepted state intact. Stop any publication that requires that observation.

`Law::coefficients` returns `[a,b,c,d]` for `(a*x²+b*x+c)/d` with positive denominator. The example finds `[1,0,9,9]` and gives `10/9` and `13/9`. Predictions beyond the observations are conditional. The finite-grid test checks all 14,641 output quadruples at four fixed inputs against third differences. Further checks cover negative curvature, exact fractions, values above 2⁵³, contradictions and overflow. See the [degree discovery protocol](../docs/DISCOVERY.md).

**Laws with exceptions.** `robust::infer` acquires an exact law although a limited number of rows disagree with it. It names those rows and proves that no other law fits as many, or reports a tie, a proven absence or that it could not decide. A row that disagrees is not necessarily an error. See the [guide, proofs, measurements and limits](../docs/EXCEPTIONS.md). `cargo run --locked --offline -p soul-runtime --example debt_to_the_penny` applies it to twelve days of U.S. Treasury figures.

**Laws behind rounded values.** `rounded::infer` does the same for a column that was rounded, such as a percentage, a rate or an average. You state how it was rounded and how fine the weights may be. The answer is about every law on that step. See the [guide, proofs, measurements and limits](../docs/ROUNDING.md). `cargo run --locked --offline -p soul-runtime --example census_change` applies it to twelve rows of census data.

## Exact relations

`relations::Discovery` receives complete column profiles for up to eight columns on each side. Equal row counts, complete unique keys and matching domain signatures identify candidates. The caller must measure the entire domain overlap for every candidate. Only one surviving correspondence can be reported. The 32-byte numerical state holds counts and masks. The CLI retains full string sets to supply evidence. Tests compare all 225 pairs of four-element subsets of a six-value domain with set equality.

`relations::CompositeDiscovery` extends the search to two-component correspondences and requires complete tuple counts and independent overlap proofs. `affine_keys::Discovery` uses exact extrema and sums to propose transformed integer keys. Its optional sum of squares can prune impossible transforms. A surviving transform still requires a full comparison. The library cannot infer permission to use a source, its current version or the business meaning of a join.

See the [scalar](../docs/RELATIONS.md), [composite](../docs/COMPOSITE.md) and [transformed](../docs/TRANSFORMED.md) protocols, plus the [second-moment extension](../docs/SOUL-RUNTIME.md).

## Controlled transfer

`transfer::Engine` learns a four-byte summary of nine complete seven-switch lessons. A separate recipient can test a new task with this summary, reject a mistaken family and withhold when compatible explanations disagree. Each learner owns its own state. The caller decides whether to import a particular summary. See the [worked example and limitations](../docs/TRANSFER.md) and [independent contract tests](tests/transfer_contract.rs).

The same code can be embedded as a local path dependency. Preserve the full workspace and the matching [source history](../docs/SOUL-RUNTIME.md) for reproducibility. The [license](../LICENSE) and [notices](../THIRD_PARTY_NOTICES.md) travel with the source.
