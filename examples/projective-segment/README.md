# Read exact projective results from JavaScript

This example builds a separate WebAssembly module. It keeps one learned program and current grid per module instance. JavaScript supplies current observation pairs, appends each supported learned stage, and reads exact values using `BigInt`. The optional module has no dependency on the original transfer ABI.

From the repository root, use Rust 1.97.1 with `wasm32-unknown-unknown` and `rust-src` installed, Python 3.11 or newer, and Node.js with WebAssembly and `BigInt` support. The build command gives the module a reproducible virtual source root.

```sh
python3 -B tools/build_wasm.py --projective-segment
node examples/projective-segment/verify.mjs \
  target/remapped-projective-segment/wasm32-unknown-unknown/release/soul_portable_projective_segment.wasm
```

```js
import {openProjectiveSegment} from './segment.mjs';

const {instance} = await WebAssembly.instantiate(wasmBytes);
const program = openProjectiveSegment(instance);
for (let stage = 0; stage < 2; stage++) {
  for (const x of [2n, 3n, 4n, 5n]) {
    const observation = program.observe([x, 1n], [1n, x]);
    if (observation.status !== 'ok') throw new Error(observation.status);
  }
  const append = program.appendStage();
  if (append.status !== 'ok') throw new Error(append.status);
}
const grid = program.setGrid([-2n, 1n], [2n, 1n], 5);
if (grid.status !== 'ok') throw new Error(grid.status);
console.log(program.at(1)); // {status: 'ok', numerator: -1n, denominator: 1n}
console.log(program.at(2)); // {status: 'pole'}
```

Inputs use signed 64-bit `BigInt` coordinates. Results preserve the Engine's signed 128-bit numerator and denominator. `setGrid` takes the actual compact affine input description and returns either `certified` or `literal` mode on success. Both modes report the current value, pole or checked overflow at an index. For an existing arbitrary list, use `evaluate` on each actual point. The API carries no file or authorization authority.

A successful append requires fresh observations for the next stage and drops the previous grid. `clearObservations` discards the pending observations. `reset` starts a new program. Keep one instance per independent program. The example only certifies the current input and program. The verification command checks behavior and makes no performance claim.
