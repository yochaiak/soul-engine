# Use scoped transfer from WebAssembly

This optional example exposes the existing Rust `authorized_transfer::Instance` to a browser or Node.js. Use `soul_scoped_wasm.wasm` from the [0.3.1 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.1) or build the module from source. For the legacy `soul_wasm.wasm` release asset, use the [legacy JavaScript host](../legacy-wasm/README.md).

From the repository root with Rust, Node and the `wasm32-unknown-unknown` target installed, build and exercise it offline.

```sh
export CARGO_TARGET_DIR="$PWD/target/scoped-wasm"
cargo build --locked --offline --release \
  --manifest-path examples/scoped-wasm/Cargo.toml --target wasm32-unknown-unknown
node examples/scoped-wasm/verify.mjs \
  "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/soul_portable_scoped_transfer.wasm"
```

To reproduce `soul_scoped_wasm.wasm` byte for byte, also install the `rust-src` component and run `python3 -B tools/build_wasm.py --scoped-transfer` from the verified source package.

Pass trusted module bytes or a compiled `WebAssembly.Module` to the dependency-free JavaScript host. Each learner uses a separate WebAssembly instance. Identity, scope, generation and lesson words use unsigned `BigInt` values so every Rust `u64` is representable.

```js
import {openScopedWasm} from './scoped.mjs';

const createLearner = await openScopedWasm(await moduleFile.arrayBuffer());
const peer = createLearner({scope: 1n, identity: 22n, generationFloor: savedFloor});
const imported = peer.importGrant(verifiedPermit, receivedEnvelope);
if (imported.status === 'ok') {
  const report = peer.inspect(5);
  console.log(report.status, report.origin, report.observations);
}
```

`verifiedPermit` is the trusted application's authorization for `{scope, source, recipient, generation, profile}`. Its profile is a four-byte `Uint8Array`. A learner submits a complete 128-row truth table with `learn(low, high)` and can read its own profile with `localProfile()` after nine lessons. `exportGrant(permit)` emits the same [44-byte SULK v1 envelope](../../core/AUTHORIZED-TRANSFER.md) as Rust. The recipient separately supplies current observations through `observe(row, bit)`. Inspection distinguishes an underdetermined result, a contradicted family and a conditional bit. Even a conditional bit with an observed row still needs independently verified evidence before the application can use it as a fact.

`resetCurrent()` clears current observations and keeps the selected family. `revoke(permit)` clears the active grant and its observations and returns the generation floor. The trusted host authenticates permits, verifies module provenance, and persists the floor before granting access across sessions. On restart the host restores the floor from its own trusted store. The example contains no identity provider or durable store.

The command-line verifier checks isolation, a fixed envelope byte sequence, refusal for every altered byte, 128 conditional predictions against known ground truth, contradiction, reset and revocation. It opens a fresh recipient with the saved floor and checks old and newer grants.
