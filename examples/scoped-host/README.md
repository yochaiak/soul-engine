# Restart a scoped Rust or JavaScript client after staging a replacement

This offline example transfers a synthetic seven-switch profile from a donor to a recipient. The host saves the approved SULK envelope and eight checked observations with a revocation floor. Recovery rebuilds the recipient and verifies all 128 predictions against the fixture. The record holds inputs and authority state. Answers are derived anew on each recovery.

## Run from the Engine source root

Use Rust and Cargo from the local toolchain and a private disposable directory on a local POSIX filesystem. These commands work from an extracted Engine source archive and use the included runtime crate.

```sh
scratch="$(mktemp -d)"
export CARGO_TARGET_DIR="$scratch/target"
cargo build --manifest-path examples/scoped-host/Cargo.toml --locked --offline
client="$scratch/target/debug/soul-scoped-host"

"$client" start "$scratch/store" > "$scratch/before.txt"
"$client" stage "$scratch/store"
"$client" recover "$scratch/store" > "$scratch/after.txt"
cmp "$scratch/before.txt" "$scratch/after.txt"
"$client" recover "$scratch/store" > "$scratch/repeated.txt"
cmp "$scratch/after.txt" "$scratch/repeated.txt"
cat "$scratch/after.txt"
```

The answer line is `128 fixture predictions 96969696969696969696969696969696`. Recovery checks that generation 2 is refused at floor 2 before importing the approved generation 3. When replacing the committed record, the host publishes the floor and envelope in one same-directory replacement. A successful recovery then prints `Refused generation 2 at floor 2` to standard error.

`start` creates a new store and publishes fixture generation 2. `stage` prepares a replacement and exits after writing it. `read` replays the committed generation without touching staged data. `recover` validates the staged generation, restores its observations and replaces the committed record. Another fresh process replays the same committed generation. A malformed staged record stops recovery with a diagnostic and preserves both records for examination.

Run the separate-process fixture with:

```sh
cargo test --manifest-path examples/scoped-host/Cargo.toml --locked --offline
```

## Switch hosts

With Node.js and the Rust `wasm32-unknown-unknown` target installed, use the same directory with the WebAssembly client after the Rust example.

```sh
cargo build --manifest-path examples/scoped-wasm/Cargo.toml --release --locked --offline --target wasm32-unknown-unknown
module="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/soul_portable_scoped_transfer.wasm"
node examples/scoped-host/host.mjs "$module" read "$scratch/store" 2
node examples/scoped-host/verify.mjs "$client" "$module"
```

Both hosts use the same fixture record. It has an 11-byte ASCII `SOUL-HOST/1` header, two single-byte generations (revoked-through and active), eight two-byte observations, and the 44-byte SULK v1 envelope. Generation 2 is valid with floor 0, and generation 3 is valid with floor 2. The compact record and its fixed grants belong to this example.

The interoperation test uses fresh processes in both directions. It creates four partial stages by exiting after the header, grants, observations, and part of the envelope. It also tests a complete malformed stage and an older record with a separately pinned floor. Refusals preserve the stored bytes. A complete staged generation is recoverable by either host, and both hosts produce byte-identical records and check all 128 predictions.

## Embed a batch preview in a local application

The synthetic fixture also models a form with seven presentation flags. The three low bits toggle the preview contrast. The four high bits represent other presentation settings. A row is the integer encoding of a submitted form. The trusted fixture computes the expected style from the low three bits independently of the Engine.

After the replacement walkthrough above, use the same committed store with either host.

```sh
"$client" preview "$scratch/store" 2 0 5 7 57 127
node examples/scoped-host/host.mjs "$module" preview "$scratch/store" 2 0 5 7 57 127
```

Both commands return the same JSON line. An application can use `items` to apply the styles in request order.

```json
{"format":"soul-host-preview/1","scope":30,"activeGeneration":3,"revokedThrough":2,"verifiedRows":128,"observationsReplayed":8,"retainedBytes":73,"items":[{"row":0,"style":"plain"},{"row":5,"style":"plain"},{"row":7,"style":"contrast"},{"row":57,"style":"contrast"},{"row":127,"style":"contrast"}]}
```

A batch accepts 1–128 canonical integer row arguments from 0 to 127 and an explicit trusted floor. Each batch imports one active receipt, replays eight observations and checks all 128 predictions before returning any style. At floor 2, the recovery fixture also reconstructs the old nine-lesson donor and verifies its stale grant is refused. The command reads the existing 73-byte committed record and never persists requested rows, generated answers or additional state. An older snapshot, malformed record or out-of-range row exits with a diagnostic, produces no JSON and leaves the store intact.

On a macOS arm64 M4 Pro, 12 fresh processes per host ran the same five-row batch from the extracted source kit. The Rust host and Wasm module were release builds from Rust 1.97.1, with Node 24.10.0 running the JavaScript host.

| Host | Median wall time | Median peak process RSS | Bytes retained |
| --- | ---: | ---: | ---: |
| Rust | 4.71 ms | 1,556,480 bytes | 73 |
| Node and WebAssembly | 31.81 ms | 46,555,136 bytes | 73 |

To repeat the measurement on macOS, build the Rust host with `--release` and prefix the two preview commands with `/usr/bin/time -l`. Wall time and peak RSS cover the entire process, including startup, module loading, verification, JSON output and exit.

## Host boundary

The example embeds the trusted fixture grants, profile and observations. The host must establish those independently in a real integration. Each command assumes exclusive access to a trusted local POSIX store. Acknowledge revocation only after publishing the replacement. Both `read` and `recover` accept an optional minimum revocation floor, which the caller must obtain from an independent trusted source to detect an older snapshot. In the example, a caller that has acknowledged floor 2 passes `2` on later restarts. This process-exit fixture assumes stable directory metadata and exclusive access. For wire fields and authorization semantics, see [Scoped Boolean transfer](../../core/AUTHORIZED-TRANSFER.md).
