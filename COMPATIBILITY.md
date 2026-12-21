# Compatibility and integration

This source candidate groups the Rust library, command and WebAssembly adapter in a single workspace at **0.2.0-rc.2**. The packages have `publish = false`. Use the source manifest and exact artifact digests to identify a build. A package version by itself can identify multiple development revisions.

| Surface | Compatibility in this kit |
| --- | --- |
| Rust `soul-runtime` | Existing numerical and interaction-profile APIs plus the new exact projective and explicit authorization interfaces. Update an exact dependency pin to the candidate version and compile against the delivered source. Rust layout and raw memory are outside the interchange contract. |
| Native `soul` | Preserves `affine`, `discover` and `relate` from the historical `soul-core`. Update executable paths in old scripts. There is no second executable alias. A legacy usage diagnostic for an unrecognized verb still names `soul-core`. |
| Native learner | [Line protocol](docs/API.md#persistent-command-mode) on standard streams, without arguments. A process owns one history. A refused command returns `error`. |
| Wasm interface 1 | [Scalar calls](contracts/wasm-1.md). No pointer protocol. Successful training returns the individual lesson mask in Wasm and the cumulative mask and count on the CLI. |
| `interaction-profile/1` | Experimental four-byte interchange. A big-endian scalar carries the packet to Wasm. Use canonical lowercase hexadecimal text for JSON. The CLI parser also accepts uppercase hexadecimal on input. Hosts must validate the [canonical representation](contracts/interaction-profile-1.schema.json). |
| `transfer-receipt/1` | Research owns the native study receipt and independent verification. Never pass a receipt, generator seed or expected result into the learner. |

**Upgrade safely.** Keep the former build and immutable inputs. Before switching, check an isolated candidate against [numerical and transfer fixtures](PORTABILITY.md). A new profile version must reject unsupported bytes without changing the selected family. If a comparison fails, retain both results and return to the previous build. Avoid implicit profile conversion or state dumps.

**SOULDEX boundary.** Desktop and Workbench 0.70.0 used a matching five-file numerical snapshot before the transfer module was added. The application owns user authorization, brokers, factual review and full-source verification. Its internal `crates/engine` package is separate. Nothing here installs Desktop, Workbench, Enterprise or a data runtime. This release has no qualified drop-in product integration. A consumer must pin a specific kit and repeat its own grant, revocation, correctness and refusal checks.

**Research boundary.** The optional [companion protocol](docs/COMPANION.md) identifies the observation and decision rules for the formal native study. The companion [offline demo](docs/COMPANION.md) uses the Wasm adapter. Keep artifact, protocol and verifier versions together when quoting a result. Engine's tests run independently of both.

## Application boundary in Cycle 12

Desktop 0.72.0 at 0ea6560 uses deterministic literal document lookup and the existing conventional current-query verifier. It consumes a pinned numerical core. The credit-based certificate learner, binary operator transfer studies and reversible interaction law at research revision add965c remain research records outside the portable runtime.

## Cycle 13 boundary

The separately evaluated SOULDEX 0.73.0 build at `6ce6769641e46647255e6fd6f2731605968dfbd6` adds deterministic Word arithmetic. Research revision `9e0d960c39fd770993ac5064deff63655bada7b7` archives generated inquiry strategies. Neither changes the four-byte format, the numerical runtime or its verification boundary. The accompanying Research lab fixes a direction label on reveal. Old receipts replay unchanged.

## Projective candidate interfaces

The original four-byte interaction profile and Wasm interface 1 retain their own contracts. The fixed authorized and projective candidate envelopes have different formats, scope and generation requirements. Their current observations are supplied separately. The projective Rust API and separate WebAssembly examples are described in the [candidate guide](docs/0.2.0-rc.2.md).
