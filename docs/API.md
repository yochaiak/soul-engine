# Rust and command interfaces

Use the [source workspace](../Cargo.toml) to build the `soul-runtime` library and the `soul-cli` binary together. The optional [WebAssembly interface](../contracts/wasm-1.md) exposes only controlled transfer. The examples use synthetic inputs, except `debt_to_the_penny`, which contains twelve public rows from the U.S. Treasury. The host owns data provenance, authorization, complete-source checks and publication.

## Embed the library

With the complete Engine source placed under your application's `vendor/soul-engine/`, add the path to the consuming Cargo manifest. Keep the exact release source with the application.

```toml
[dependencies]
soul-runtime = { path = "vendor/soul-engine/core" }
```

The library name in Rust is `soul_runtime`. A conditional numerical result can be inspected directly.

```rust
use soul_runtime::polynomial::Learner;

fn main() {
    let mut observations = Learner::default();
    for (x, y) in [(-3, 2), (0, 1), (3, 2), (6, 5)] {
        observations.push(x, y).unwrap();
    }
    let law = observations.infer().unwrap();
    assert_eq!(law.coefficients(), [1, 0, 9, 9]);
    assert_eq!(law.evaluate(-2).unwrap(), (13, 9));
}
```

The example uses known valid inputs. In a real consumer handle every error and stop a population-wide claim if any required observation was refused. A successful calculation on an accepted prefix cannot certify the remaining rows.

| Public Rust surface | Evidence and result | Failure to handle |
| --- | --- | --- |
| `Context`, `Scope`, `Readout` | At most 16 ordered pushes per channel. Context accepts nonzero signed eighths from −16 to 16. Scope accepts a boolean for ±4/3. Divide spin and energy numerators by the corresponding channel scales. | `InvalidPulse`, `Full` or `Invariant`. A rejected step leaves the channel unchanged. [Bound and derivation](SOUL-RUNTIME.md). |
| `affine::Moments`, `affine::Law` | Supply complete integer pairs via `push`, or independently established statistics via `from_sums`. At least three observations and nonzero input variation are needed. `infer` yields an exact line and `evaluate` returns a reduced rational. | `Insufficient`, `Underdetermined`, `Inconsistent` or `Overflow`. The input statistics cannot authenticate their own source. |
| `polynomial::Learner` | Four distinct integer inputs must support an equation of degree at most two. Further observations must agree. Repeated matching input adds no independent witness. | Uses the affine error type. Contradictions or intermediate overflow require refusal. [Study design](DISCOVERY.md). |
| `robust::infer`, `certify`, `Law` | All integer rows at once and the largest number of rows that may disagree. One input up to degree two, or a weighted sum of up to three inputs. Returns the law, the rows that disagree and what is proven about other laws. | Only `Unique` proves a single best law. Handle `Ambiguous`, `Withheld`, `Unsupported`, `NoLaw` and `Incomplete`, and `Refusal` for unusable input. Pass scratch space, or more answers stay undecided. [Guide, proofs and limits](EXCEPTIONS.md). |
| `rounded::infer`, `Law` | All integer rows at once, the rounding rule, the step of the weights and the largest number of rows that may disagree. One to three weighted inputs, optionally a divisor and a constant, three inputs in all. Returns the law behind the rounded values, the rows that disagree and what is proven about other laws on that step. | The outcomes and refusals of `robust::infer`. Every statement holds for the chosen step and rounding rule only. [Guide, proofs and limits](ROUNDING.md). |
| `relations::Discovery` | Up to eight columns per side. Complete unique profiles and matching signatures nominate candidates. Measure complete overlap for each. `infer` returns two zero-based positions. | `Invalid`, `Incomplete`, `NoMatch` or `Ambiguous`. [Scalar relations](RELATIONS.md). |
| `relations::CompositeDiscovery` | For a two-component search supply exact tuple counts and all required intersection proofs. Validate absence of a smaller key when claiming minimality. | Same relation errors. Matching domains do not determine business meaning. [Composite relations](COMPOSITE.md). |
| `affine_keys::Discovery` | `new` uses complete integer profiles. `new_with_squares` can add sums of squares to exclude impossible identifier maps. Bounds are 10¹² for absolute key values and 10⁸ rows. | Same relation errors. Matching moments still require complete overlap checks. [Original protocol](TRANSFORMED.md) and [second-moment extension](SOUL-RUNTIME.md). |
| `transfer::Engine`, `Experience`, `Profile` | [Seven-switch experiment](TRANSFER.md) with per-instance history, profile selection and at most 64 distinct target observations. | See the refusal table below. Predictions can be withheld even after valid observations. |

## Three one-shot commands

Build from the root with `cargo build --locked --offline --release -p soul-cli`. The commands read standard input to EOF. Success returns status 0. A refusal writes a diagnostic to standard error, emits no successful law and exits with status 1.

```sh
target/release/soul affine -2 8 < examples/affine.txt
target/release/soul discover 1 -2 < examples/quadratic.txt
target/release/soul relate < examples/keys.tsv
```

- `affine` and `discover` read one pair per line, separated by whitespace. Integers use canonical signed decimal within `i128`, without a leading plus, extra zeroes or negative zero. Supply at most eight evaluation inputs on the command line. The examples give `1/1` and `13/3`, then `10/9` and `13/9`.
- `relate` reads two rectangular, headerless UTF-8 TSV tables separated by a line containing only `---`. Up to eight fields per row. Whitespace-only fields count as absent. Other values use exact string equality. The adapter checks an aggregate 32 MiB limit after reading lines and retains sets in memory. The sample matches column 1 to column 2 on three rows after checking two candidates. Displayed indices begin at 1.

## Persistent command mode

Run `target/release/soul` **without arguments**. Send one ASCII command per line. Read one response before the next command. EOF closes this learner. A refused command returns `error` on stdout and leaves the process available. Check each response even if exit status is 0. Use canonical decimal indices and bits. Build an independent process per participant.

| Request | Response on success |
| --- | --- |
| `learn TABLE` | `ok COUNT MASK` in decimal. TABLE has exactly 128 zeroes or ones, setting 0 first. MASK is cumulative, excluding the constant. |
| `export` | Own completed four-byte history in eight lowercase hex digits. |
| `import HEX` or `union HEX` | `ok`. Select the profile or add a distinct alternative. Validate canonical [profile spelling](../contracts/interaction-profile-1.schema.json) at the host. |
| `observe X Y` | `ok`. X is 0–127 and Y is 0 or 1. |
| `predict` | Comma-separated surviving ranks, or `-` if none, one space, then 128 characters in setting order. `?` means withheld. |
| `reset`, `restore` | `ok`. Reset clears target observations. Restore selects the original history or cold state. Send reset first after any observation. |
| `size` | Decimal byte size of the native `Engine` type. |

Use [the native example](../examples/transfer.py) as a complete request sequence. The learner takes no seed or target generator. The separate evaluator collects evidence. This command does not expose a `transfer --seed` subcommand.

| Rust refusal | Typical cause |
| --- | --- |
| `Incomplete` | Premature export, import during partial training, restore during partial training, or no primary profile for an alternative. |
| `Invalid` | Malformed bytes, unsupported lesson, invalid setting or label. |
| `Full` | Budget exhausted, a third alternative, or a tenth lesson in a standalone `Experience`. |
| `Duplicate` | Repeated target setting within the budget. |
| `Locked` | Attempting selection after observation, or further training with an active profile or target evidence. |
| `Redundant` | Adding the same profile as its own alternative. |

Rust `predict` returns `UNKNOWN` for settings outside the seven-switch domain. Validate indices before calling it. The Wasm adapter returns −1 for an out-of-range setting. Contradictory target observations at **different** settings can eliminate a hypothesis. That is a legitimate result, separate from a refused observation.
