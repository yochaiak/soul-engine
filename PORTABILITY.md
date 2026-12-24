# Building and checking SOUL Engine offline

The source kit has three Rust 2021 workspace packages with a shared lockfile. Standalone examples have their own lockfiles. All declared Cargo dependencies resolve inside this directory. Bring a local Rust toolchain, Cargo and a working host linker before disconnecting. No account, model, application checkout or package registry is needed to run an example.

## One local build

Run from the Engine root. These examples use a POSIX shell.

```sh
cargo build --offline --locked --release -p soul-cli
target/release/soul discover 1 -2 < examples/quadratic.txt
target/release/soul relate < examples/keys.tsv
cargo test --offline --locked -p soul-runtime
```

For a separate command installation, choose an empty destination.

```sh
cargo install --offline --locked --path cli --root ./target/local
./target/local/bin/soul affine -2 8 < examples/affine.txt
```

The executable reads standard input. No-argument mode waits for a line, so an empty terminal is expected until the first command. Type `size`, then send EOF to close it.

## Recheck an exported source kit

Use Python 3.11+ with its standard library. [The local checker](tools/check.py) starts with a temporary Cargo home, target and install directory. It checks for nonlocal dependencies, tests the workspace, installs the CLI, checks all three numerical commands and five failure cases, then drives a transfer and restoration through separate native processes. It removes its scratch files on exit.

```sh
python3 -B tools/check.py
```

For native and WebAssembly parity, have Node and the `wasm32-unknown-unknown` Rust target available locally. The checker will fail if either prerequisite is missing when requested.

```sh
python3 -B tools/check.py --wasm
```

To keep the module for a host application, build into the normal Cargo output directory.

```sh
cargo build --offline --locked --release -p soul-cli
cargo build --offline --locked --release -p soul-wasm --target wasm32-unknown-unknown
node wasm/tests/parity.mjs
```

The module is `target/wasm32-unknown-unknown/release/soul_wasm.wasm`. Configure `CARGO_TARGET_DIR` consistently for Cargo and Node when using a custom build directory. [The ABI contract](contracts/wasm-1.md) describes every call. The checked build has no imported symbols. Give each learner its own unshared memory.

## Release and historical measurements

Engine 0.5.0 uses Rust and Cargo 1.97.1, Python 3.11 or newer and Node.js. `CHECKS.json` in the [0.5.0 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.5.0) identifies the native and Wasm receiver runs for its exact source archive. They passed on [Linux x86-64, Linux ARM64, macOS ARM64 and Windows x64](https://github.com/yochaiak/soul-engine/actions/runs/51596598615). The browser checks were not repeated because both Wasm modules are byte-identical to 0.3.2. Install `rust-src` and `wasm32-unknown-unknown` to reproduce the distribution modules. The scoped module is a separate artifact and uses the host's verification and generation storage. [Scoped Wasm example](examples/scoped-wasm/README.md).

For 0.3.0, use Rust and Cargo 1.97.1, Python 3.11 or newer, Node.js with WebAssembly support and the `wasm32-unknown-unknown` target. Add the `rust-src` component to reproduce the distribution module. See `CHECKS.json` in the [0.3.0 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.0) for the qualification of that particular archive and its execution targets.

The [Windows Server 2025 x64 receiver](https://github.com/yochaiak/soul-engine/actions/runs/50813209336) verified the same published source archive with Rust 1.97.1. It passed 56 native workspace tests, the Rust embedding example, an offline install of `soul.exe`, exact numeric and refusal checks, and native transfer. The mixed-version check verified 256 predictions in each direction against 0.2.0 across fresh processes. The Windows job uses Cargo offline after provisioning. The separate POSIX filesystem examples and Wasm parity have their own checks.

The [Ubuntu 24.04 ARM64 receiver](https://github.com/yochaiak/soul-engine/actions/runs/50815726603) verified the published archive with the native `aarch64-unknown-linux-gnu` toolchain and Rust 1.97.1. After provisioning, the source build and execution ran in a network namespace containing only loopback. All 56 workspace tests, the scoped-host recovery fixture, source installation, numerical checks, transfer and the embedding example passed. The scoped transfer replay verified 256 predictions in each direction against 0.2.0. The rebuilt WebAssembly module matched the published bytes.

From the extracted source directory in PowerShell, build and run the numeric example with a preinstalled Rust toolchain and MSVC linker.

```powershell
cargo build --offline --locked --release -p soul-cli
Get-Content 'examples/quadratic.txt' | & '.\target\release\soul.exe' discover 1 -2
```

The earlier platform survey used Rust and Cargo 1.97.1, Python 3.14.6 and Node 22.19.0 on a single Apple Silicon Mac. These are recorded versions.

| Target | Evidence from the earlier survey |
| --- | --- |
| `aarch64-apple-darwin` | Native library tests, CLI source installation, numerical examples, transfer, removal and replay. |
| `wasm32-unknown-unknown` | Library and adapter built. Transfer executed in Node on the same Mac. |
| `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | Library cross-compiled only. |
| `x86_64-pc-windows-msvc` | Library cross-compiled only. |
| `aarch64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim` | Library cross-compiled only. |

For a preinstalled Rust target, repeat a library build with `cargo build --offline --locked --release -p soul-runtime --target TARGET`. Library compilation cannot verify host linking, package installation, browser behavior or application integration on a different machine. A new supported target needs actual execution and refusal checks.

The recorded run passed 22 numerical and six transfer tests. The parity suite used eight deterministic seeds in both directions, 65 native sessions and 65 Wasm instances. It checked 9,939 native commands and compared 419 full prediction vectors and surviving ranks with an independent calculation. These are engineering tests. Keep the separate [prospective result](docs/TRANSFER.md) and any browser qualification distinct.

The Rust `Engine` occupied 4,224 bytes on both checked execution targets. The handoff is four bytes. Neither number measures total process memory, Wasm memory reservation or browser resources. Tests compare observable behavior. They make no binary reproducibility, hardware efficiency or physical energy claim.
