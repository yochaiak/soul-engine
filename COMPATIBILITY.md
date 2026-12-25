# Compatibility and integration

SOUL Engine **0.5.0** groups the Rust library, command and WebAssembly adapter in one workspace. The packages have `publish = false` and resolve through local paths. Pin the source archive digest as well as the version. The compatibility references are the [published 0.1.0 source and WebAssembly](https://github.com/yochaiak/soul-engine/releases/tag/v0.1.0) for legacy behavior and the published [0.2.0](https://github.com/yochaiak/soul-engine/releases/tag/v0.2.0) and [0.3.0](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.0) source for the scoped Rust exchange.

| Stable surface | Compatibility and scope |
| --- | --- |
| Rust `soul-runtime` | Recompile consumers of the existing numerical and four-byte learner APIs against the delivered source. Update exact Cargo pins to `=0.5.0`. Rust layouts, raw memory and serialized state dumps are outside the supported interchange. |
| Rust `robust` | New in 0.4.0. [Laws with exceptions](docs/EXCEPTIONS.md) states what each outcome proves, and that meaning carries forward. A later release may prove more, so `Withheld` or `Incomplete` can become a proven answer for the same rows. Match on the outcome and do not store "not proven" as a property of the data. Since 0.5.0 `infer` decides more cases when it gets scratch space, and `Fit`, `Outcome` and `Inference` have a type parameter with a default. Code written for 0.4.0 compiles unchanged, with one exception. A value such as `Outcome::NoLaw` that is stored where nothing states its type needs the annotation `Outcome`. |
| Rust `rounded` | New in 0.5.0 and additive. [Laws behind rounded values](docs/ROUNDING.md) states what each outcome proves. The rules for `robust` apply here as well. Every statement holds only for the step and the rounding rule in the call, so store both with the result. |
| Native `soul` | `affine`, `discover` and `relate` retain their [documented inputs, results and refusal behavior](docs/API.md#three-one-shot-commands). Use `soul` in scripts. For an unrecognized verb the historical usage text still names `soul-core`. |
| Native learner | The [line protocol](docs/API.md#persistent-command-mode) uses standard streams and one process per learner. A refused command returns `error` and leaves the process available. A successful `size` call reports the local build's size. |
| Wasm interface 1 | The [contract](contracts/wasm-1.md) fixes import and export behavior, scalar calls and refusal without state change. A learner uses a separate instance. Successful training returns the individual lesson mask in Wasm and the cumulative mask and count on the CLI. The `state_bytes` value describes the local build. |
| `interaction-profile/1` | The four-byte format is the supported handoff for the original learner. A big-endian scalar carries the packet to Wasm. Hosts validate the [canonical lowercase JSON representation](contracts/interaction-profile-1.schema.json). The CLI also accepts uppercase hexadecimal on input. |
| SULK version 1 | The [44-byte scoped Rust envelope](core/AUTHORIZED-TRANSFER.md) has the same layout and scope in 0.2.0, 0.3.0, 0.3.1, 0.3.2, 0.4.0 and 0.5.0. Recompile clients against 0.5.0. The host supplies a verified permit and retains the recipient generation floor. The optional [scoped Wasm module](examples/scoped-wasm/README.md) accepts the same envelope. |

## Upgrade and rollback

Keep the previous verified executable or module, the original profile and the host's immutable observation log. Install 0.5.0 in a separate directory. Start fresh learners for each release, import the same valid profile before supplying target observations and replay the same recorded requests. Compare the results and refusal behavior before switching to 0.5.0. An unsupported or malformed profile must be refused without changing the previously selected family or its predictions. Use the [offline checks](PORTABILITY.md) and [historical replay procedure](RELEASE.md#repeat-the-010-comparison).

If an installation, replay or refusal check differs, keep the active host records intact and retain both results. Restart the previous verified build in a fresh process or Wasm instance. Import its last verified profile and replay the retained observations. The host owns selection of the active build, storage and backup recovery.

For scoped Rust transfer, run the [two-way compatibility replay](RELEASE.md#repeat-the-scoped-020-comparison). Preserve the verified authorization and latest generation floor when falling back to the previous build. Restore current observations from the retained log after reopening a verified scope.

The [offline native host example](examples/host-migration/README.md) demonstrates an interrupted upgrade, retry and exact rollback in a disposable store. The host changes its own record format while keeping the Engine profile and ordered observations intact.

**SOULDEX boundary.** The published [Desktop 0.76.0](https://github.com/yochaiak/souldex-public/blob/desktop-v0.76.0/desktop/releases/engine.lock) contains its own pinned copy, derived from Engine 0.1.0 with a Desktop extension and the `robust` module of Engine 0.4.0. Its table check uses that module. Desktop and Workbench 0.70.0 used a matching five-file numerical snapshot before the transfer module was added. The application owns user authorization, brokers, factual review and full-source verification. Its internal `crates/engine` package is separate. Nothing here installs Desktop, Workbench, Enterprise or a data runtime. This release has no qualified drop-in product integration. A consumer must pin a specific kit and repeat its own grant, revocation, correctness and refusal checks.

**Research boundary.** The optional [companion protocol](docs/COMPANION.md) identifies the observation and decision rules for the formal native study. The companion [offline demo](docs/COMPANION.md) uses the Wasm adapter. Keep artifact, protocol and verifier versions together when quoting a result. Engine's tests run independently of both.

## Application boundary in Cycle 12

Desktop 0.72.0 at 0ea6560 uses deterministic literal document lookup and the existing conventional current-query verifier. It consumes a pinned numerical core. The credit-based certificate learner, binary operator transfer studies and reversible interaction law at research revision add965c remain research records outside the portable runtime.

## Cycle 13 boundary

The separately evaluated SOULDEX 0.73.0 build at `6ce6769641e46647255e6fd6f2731605968dfbd6` adds deterministic Word arithmetic. Research revision `9e0d960c39fd770993ac5064deff63655bada7b7` archives generated inquiry strategies. Neither changes the four-byte format, the numerical runtime or its verification boundary. The accompanying Research lab fixes a direction label on reveal. Old receipts replay unchanged.

## Experimental interfaces

The [projective Rust API and separate WebAssembly examples](docs/0.2.0-rc.2.md) and projective transfer envelopes are opt-in experiments. Their formats, scope and generation requirements differ from the four-byte handoff. Their current observations are supplied separately. The Research [`transfer-receipt/1` format](contracts/transfer-receipt-1.schema.json) belongs to the evaluator, which keeps study receipts, generator seeds and expected outcomes outside the learner.
