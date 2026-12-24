# Scoped Boolean transfer

The Rust `authorized_transfer` module adds an explicit host-authorization boundary around the exact seven-switch learner. The SULK v1 wire format is the same in every release from 0.2.0 to 0.5.0. The native command and WebAssembly interface 1 exchange the [four-byte interaction profile](../COMPATIBILITY.md). The scoped envelope is available through the explicit Rust API and the optional [scoped WebAssembly module](../examples/scoped-wasm/README.md).

A learner derives its own four-byte interaction-order profile from nine completed Boolean lessons. The host verifies the actual grant and creates a `Permit` for a single source, recipient, scope, expected profile and generation. Authorization and transport trust belong to that host. Only the source's own learned profile is eligible for export. Current observations, prediction witnesses, lessons and answers remain local.

| Byte offsets | Meaning |
| --- | --- |
| 0–3 | ASCII `SULK` |
| 4 | Envelope version 1 |
| 5–7 | Reserved bytes, each zero |
| 8–15, 16–23, 24–31, 32–39 | Scope, source, recipient and generation, each an unsigned 64-bit little-endian value |
| 40–43 | Exact [`interaction-profile/1` bytes](../contracts/interaction-profile-1.schema.json) |

Version 1 accepts exactly 44 bytes. The host assigns nonzero identifiers and must distinguish source from recipient. Generation must be nonzero and newer than the recipient's host-supplied floor. Extensions to the layout require another supported version. Reserved bytes, trailing bytes and unknown versions are refused. A refused import leaves the selected family, evidence and generation unchanged. Each recipient accepts at most one active grant at a time.

Current target observations remain confined to the recipient. `conditional_prediction` exposes a mathematical prediction from the transferred family conditioned on currently observed rows; even valid and explicitly authorized profiles can be misleading and the result must not enter verified factual memory without independent current evidence. Explicit `revoke` identifies the actual active grant, clears target observations/reductions, restores the recipient's own training or cold state, and returns the generation floor. Host persists that floor across process restart; reopening an instance with the preserved floor rejects stale reimport. Rollback of the host's authorization store is outside the core's trust boundary. The library performs no implicit I/O or durable persistence. Consumer integration requires independent permission, source scope and current-outcome verification.

The actual synthetic transfer tests derive a donor profile from nine lessons, transfer it to an isolated recipient with matched authorization, observe eight current rows of another parity task, compare 128 predictions with direct ground truth, and compare the cold recipient. A counterexample uses a quadratic task satisfying the first eight observations: the valid transferred linear family predicts a wrong hidden value, then withholds when contradicted. Wrong recipient/scope, corruption in each envelope byte, truncation, stale replay after revocation and restart are checked. No generalization or economic superiority is asserted by these contract fixtures.

The [native process fixture](tests/authorized_process_transfer.rs) starts a donor and two successive recipient processes. It checks the 44-byte export, scoped and version refusals, and all 128 conditional predictions after separately supplying target observations. It revokes the first grant, saves the returned floor in a trusted test directory and verifies a fresh recipient refuses the old grant before recovering the same predictions under a newer grant. It also checks that a denied revocation preserves active evidence and that a successful revocation restores the local family. The fixture models a completed revocation followed by a process restart. The host owns durable authorization storage and must preserve the generation floor before making transferred state available beyond the session.

Run the scoped process test and the two in-process contract suites offline:

```sh
cargo test --locked --offline -p soul-runtime --test authorized_process_transfer
cargo test --locked --offline -p soul-runtime --test authorized_transfer --test transfer_contract
```


See [the two-way archive verification](../RELEASE.md#repeat-the-scoped-020-comparison) to replay old and new donors, recipients and reopened processes against one another.

## Read-only conditional prediction inspection

The additive portable `Instance::inspect_prediction(input)` exposes the current selected family origin (no acquired profile, local acquired experience or imported authorized generation), number of accepted current observations, whether the queried input was actually observed, exact surviving equation rank and a typed prediction status. Invalid input, a family contradicted by current evidence, and underdetermination have distinct statuses; any available bit is explicitly conditional. The observed-row flag exposes only the identity of a previously accepted observation, not its contents or authenticity. An accepted contradictory row can therefore remain marked as observed while the invalid family gives no prediction. The caller retains and independently verifies the actual observation.

The inspector reads the existing exact kernel reductions and bitset without an additional cache or learner state. It changes neither the wire format nor the legacy conditional prediction interface. A current reset clears observation count and row presence while retaining active family authorization; revocation restores the local or cold family, clears current reductions and retains the host generation floor. A fresh rejected or stale grant cannot affect the report. The numerical rank is the rank of the supplied family equations rather than a statistical confidence estimate. This is inspectable mathematical provenance, not proof of generalization or economic advantage.

## Read-only options for further inquiry

`Instance::inquiry_options()` classifies every currently unobserved input of the selected single Boolean family. For a consistent family, an input's monomial row reduces either to a nonzero residual or to zero. A nonzero residual adds exactly one independent GF(2) equation for either independently observed bit and halves the remaining coefficient configurations. A zero residual determines a conditional bit. Observing the opposite bit falsifies the family; observing the predicted bit leaves the rank unchanged and consumes an observation. Three disjoint masks identify these rank-increasing, conditionally zero and conditionally one inputs. Their union is precisely the unobserved input set whenever the status is `Ready`.

The remaining budget is the existing admission limit minus accepted current rows. Partial local training, exhausted observation admission and a contradicted family have distinct unavailable statuses with empty actionable masks, in that precedence order. Exhaustion can leave unanswered inputs. The operation reads existing reductions and row identities with bounded iteration over at most 128 inputs, adds no learner state, and issues no new observations. The host determines what data it is authorized to acquire and independently verifies each actual outcome. An acquired family and its inquiry options remain conditional and can be misleading. The supplied GF(2) family and rank criterion are established mathematics. Any autonomous selection policy and economic advantage need separate empirical evidence.

## Exact effect of one proposed observation

`portfolio_observation_effect(instances, input)` adds a read-only explanation for a single currently unobserved input. It reuses the scope, identity and identical admitted observation validator used by `portfolio_inquiry`. Each bit denotes one caller-supplied instance in its supplied order, with up to eight distinct identities. The returned viable positions identify all consistent complete families. For a ready portfolio these positions partition into rank-increasing, fixed-zero and fixed-one masks. For either independent observed response, the rank-increasing families survive with one additional independent equation. Fixed families survive only if their fixed response is observed, with unchanged rank. The two survivor masks intersect exactly in the rank-increasing mask and their union is the viable mask. Correctly classified already-contradicted families cannot revive by extending the same observations.

A caller may inspect only a particular authorized observation instead of computing a complete 128-input inquiry map. The operation performs at most one prediction reduction for each viable instance and needs no new persistent cache. It refuses invalid or already observed inputs, and unavailable portfolios have empty actionable masks with their existing readiness status and viability metadata. Identical family profiles may occur in distinct instances; positions identify mathematical alternatives and carry no probability or independent-evidence weighting. The host determines which observation is authorized, obtains and independently verifies the actual response, and respects the current task, authorization and observation limits. The GF(2) partition is exact for the bounded supplied families; actual acquisition cost and usefulness depend on the host and task.
