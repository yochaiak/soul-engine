# SOUL WebAssembly interface 1

The `soul-wasm` crate adapts the Rust [transfer Engine](../docs/TRANSFER.md). It exports one private linear memory and nine scalar functions. The checked module has no imports. Compile one module and instantiate it separately for every learner. Each instance owns its training summary, profile selection, seen-row mask and two bounded systems of equations.

```js
const module = new WebAssembly.Module(bytes)
if (WebAssembly.Module.imports(module).length !== 0) throw Error('unexpected import')
const a = new WebAssembly.Instance(module).exports
const b = new WebAssembly.Instance(module).exports
if (a.memory.buffer === b.memory.buffer) throw Error('memory alias')
```

Keep the compiled module in a trusted host. Give each worker a distinct instance. Do not share memories, views, storage or hidden answers. The host can inspect exported memory. Isolation inside an honest host does not protect against a party that controls the runtime. Use synthetic examples. Discard the instance when a fresh training history is needed.

## Calls

All arguments are unsigned 32-bit values carried by Wasm `i32`. Validate before crossing the boundary. JavaScript silently converts fractions, out-of-range numbers and missing arguments. Check integer type, arity, width and bounds before packing bytes. Results are signed `i32` except for the void reset. A refused operation returns `-1` and preserves the previous state.

| Function | Valid input | Result |
| --- | --- | --- |
| `learn(a,b,c,d)` | One complete 128-bit truth table as four words. Setting `x` is bit `x % 32` of word `floor(x/32)`, least significant bit first. | Order mask for **this lesson**. After nine successful lessons the aggregate becomes active. |
| `profile()` | No arguments | Own history as a four-byte big-endian word. Returns `-1` before nine valid lessons, even if a profile has been imported. |
| `load(p,0)` | Valid profile, no pending partial training or target observations | Replace active selection. Returns 0. Own history stays intact. |
| `load(p,1)` | One selected profile, a distinct second profile, no target observations | Keep both hypotheses. Returns 0. Refuses a third profile. |
| `observe(x,y)` | Unique setting 0–127 and value 0 or 1. At most 64 observations. | Returns 0 even if the evidence rules out every hypothesis. |
| `predict(x)` | Setting 0–127 | 0, 1 or 2 for withheld. Withhold if no hypothesis survives, an output varies or the survivors disagree. |
| `rank(i)` | Index in surviving hypotheses, in selection order starting at 0 | Rank of the indicated survivor. Returns `-1` for no such survivor. An inconsistent first family can leave the second survivor at index 0. |
| `reset()` | No arguments | Void. Clear target evidence and recover the original selection for that run, including discarded alternatives. Retain training and imports. |
| `restore()` | No target observations and no partial training | Return to own history, or unrestricted cold predictions if untrained. Returns 0. Call `reset()` first when observations exist. |
| `state_bytes()` | No arguments | Rust Engine size for this build. This excludes linear memory reservation, stack, host, module and evaluator. |

## Four-byte handoff

`interaction-profile/1` has exactly four octets. The first three are `01 07 09` for version, input width and complete lessons. The last octet is an OR of `1 << k` for observed orders `k` in 1 through 6. It is nonzero. Bits 0 and 7 must be clear. An intercept is always permitted. Constant-only lessons and lessons containing the seven-way product are refused. An unrestricted cold learner can consider all orders, including order seven. Cold state cannot be exported.

For example, `01 07 09 06` permits single and pair effects. As a scalar, `p = 0x01070906`. The [JSON representation](interaction-profile-1.schema.json) is exactly the eight lowercase hexadecimal characters `"01070906"`. Reject a wrong type, additional bytes, unsupported field values or noncanonical spelling before decoding. Validate the four-byte length separately for raw input. No other bytes cross the handoff. Neither counts per order nor variable identities are needed.

See the [valid and invalid vectors](vectors/interaction-profile-1.json) and [cross-runtime checks](../wasm/tests/parity.mjs). The Wasm adapter has no allocator interface, caller-supplied pointers, memory offsets or receipt inputs. The host is responsible for the generator, truth, message log, profile selection, independent evaluation and any receipt.
