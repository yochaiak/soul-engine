# Load the published Engine Wasm from JavaScript

Use the `soul_wasm.wasm` asset from [Engine 0.5.0](https://github.com/yochaiak/soul-engine/releases/tag/v0.5.0). Its bytes are the same in every release since 0.1.0. Verify it against the published checksum first. With the file already on disk, run this from the Engine source directory:

```sh
node examples/legacy-wasm/demo.mjs /path/to/soul_wasm.wasm
```

```text
Observed 0 = 1. Unseen 1 withheld. Duplicate rejected. Fresh peer withheld 0.
```

The browser-friendly module `legacy.mjs` has no Node, registry or network dependency. Give it the bytes you already obtained, for example from a user-selected browser `File`:

```js
import {openLegacyWasm} from './legacy.mjs';

const newLearner = await openLegacyWasm(await wasmFile.arrayBuffer());
const learner = newLearner();
const accepted = learner.observe(0, 1); // {status: 'ok'}
const known = learner.predict(0);     // {status: 'known', value: 1}
const withheld = learner.predict(1);  // {status: 'withheld'}
const refused = learner.observe(0, 0); // {status: 'refused'}
```

`openLegacyWasm` also accepts a compiled `WebAssembly.Module`. It checks the documented [interface 1 surface](../../contracts/wasm-1.md), which has no version function. The check covers imports, exports, nonshared memory, function arities and return status conventions. Load trusted Engine binaries and verify release checksums independently.

Use `newLearner()` once per history. The common compiled module does not share state between learners. The host validates arity and range before passing values to Wasm, so malformed JavaScript arguments throw without being coerced to integers. A valid request the Engine refuses returns a result with `status: 'refused'`. A withheld prediction carries no guessed value.

- `learn(a, b, c, d)` submits the four unsigned words of a complete truth table. A successful result carries `orderMask` for that lesson.
- `profile()` returns `{status: 'ok', wire}` with the canonical four-byte profile, or `{status: 'unavailable'}` until the instance has completed nine lessons. `load(wire, 0)` replaces the active selection. `load(wire, 1)` adds one alternative.
- `rank(index)` reports a surviving hypothesis rank or `{status: 'unavailable'}`. `reset()` clears observations and keeps the same selection. `restore()` returns to the learner's own history or cold mode, after observations have been cleared.
- `stateBytes` reports the native Engine state size. Instance memory and JavaScript overhead are separate.

The legacy profile carries interaction order information. Scoped transfer, generation and revocation use the separate [Rust contract](../../core/AUTHORIZED-TRANSFER.md).

Run the standalone checks without a Rust build:

```sh
node examples/legacy-wasm/verify.mjs /path/to/soul_wasm.wasm
```
