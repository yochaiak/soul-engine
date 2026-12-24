# Third-party notices for SOUL Engine

The [workspace lockfile](Cargo.lock) lists the local packages `soul-runtime`, `soul-cli` and `soul-wasm` at 0.5.0. The separate examples also depend only on the delivered runtime. The [release guide](RELEASE.md) gives the verification and build instructions. Use the release manifest for the exact artifact hashes.

The original 0.1.0 distribution module was 20,591 bytes with SHA-256 `eb4e064bab53b4ad26c4e6d415eb7379393f8d7ac9f288d71c84e4b328a027b7`. The [historical linker inventory](notices/rust-1.97.1/inventory.json) concerns that binary. Preserve the included Rust copyright and license records when redistributing a module built with this toolchain.

## Data in examples

[`debt_to_the_penny.rs`](core/examples/debt_to_the_penny.rs) contains twelve rows of [Debt to the Penny](https://fiscaldata.treasury.gov/datasets/debt-to-the-penny/) by the U.S. Department of the Treasury, Bureau of the Fiscal Service, retrieved on 23 December 2026. It is a U.S. Government work. The publisher offers its data [free, without restriction, and available to copy, adapt and redistribute](https://fiscaldata.treasury.gov/api-documentation/#license-and-authorization). The rows are used only by that example and do not enter the library, the command or the WebAssembly modules.

[`census_change.rs`](core/examples/census_change.rs) contains twelve rows of [Population and Housing, 2000 and 2010](https://data.wa.gov/d/tx5i-i2ja) by the Washington State Office of Financial Management, retrieved on 24 December 2026. The publisher states the licence as Public Domain. The rows are extracted from U.S. census files and are used only by that example.

## Rust runtime notices

- **Rust Standard Library 1.97.1.** Copyright The Rust Project Developers and contributors. The general terms are Apache-2.0 or MIT, with specific exceptions in the [complete installed library copyright record](notices/rust-1.97.1/COPYRIGHT-library.html). Preserve the [Apache 2.0](notices/rust-1.97.1/licenses/Apache-2.0.txt), [MIT](notices/rust-1.97.1/licenses/MIT.txt), [Unicode 3.0](notices/rust-1.97.1/licenses/Unicode-3.0.txt) and [BSD 2-Clause](notices/rust-1.97.1/licenses/BSD-2-Clause.txt) texts with that record. The library record includes components for other targets and build steps. Its list is broader than this module.
- **dlmalloc 0.2.13.** Copyright (c) 2014 Alex Crichton. The Rust target's allocator is visible in the matching link map and in an emitted source reference. The installed toolchain lists `MIT/Apache-2.0`. Its [MIT notice](notices/rust-1.97.1/dlmalloc-0.2.13/LICENSE-MIT.txt) and [Apache notice](notices/rust-1.97.1/dlmalloc-0.2.13/LICENSE-APACHE.txt) are extracted from the upstream library record. [Versioned crate](https://crates.io/crates/dlmalloc/0.2.13).
- **compiler_builtins 0.1.160.** The map identifies `__ashlti3` and `__lshrti3`. The bundled Rust source manifest states `MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)`. Keep the [complete project terms](notices/rust-1.97.1/compiler-builtins-LICENSE.txt), [LLVM exception](notices/rust-1.97.1/licenses/LLVM-exception.txt) and the [libm notice](notices/rust-1.97.1/libm-LICENSE.txt) referenced by that project. Including the latter preserves the upstream context. No particular libm function is claimed to survive linking.

The copyright record and standalone toolchain texts were copied unchanged from the installed Rust distribution. The two dlmalloc extracts decode HTML entities and normalize outer whitespace. The upstream record retains authorship and original notices. For context see [Rust licensing](https://rust-lang.org/policies/licenses/) and the [Rust target description](https://doc.rust-lang.org/stable/rustc/platform-support/wasm32-unknown-unknown.html).

## Rebuild and inspect

Use Rust 1.97.1 revision `8bab26f4f68e0e26f0bb7960be334d5b520ea452`, Cargo 1.97.1 and the installed `wasm32-unknown-unknown` libraries. The [Rust library source archive](https://static.rust-lang.org/dist/2026-07-16/rust-src-1.97.1.tar.xz) and [target archive](https://static.rust-lang.org/dist/2026-07-16/rust-std-1.97.1-wasm32-unknown-unknown.tar.xz) are the exact locations recorded by the installed toolchain manifest. Archive hashes in the inventory come from that manifest. They are distinct from direct checks of the installed files. The dlmalloc registry hash comes from the Rust library lockfile.

Run from the matching Engine source root. This POSIX example passes each path mapping as one flag, including when a directory name contains spaces.

```sh
export CARGO_ENCODED_RUSTFLAGS="$(printf '%s\037%s' \
  "--remap-path-prefix=$(rustc --print sysroot)=/rust-toolchain" \
  "--remap-path-prefix=$(pwd -P)=/soul-engine")"
CARGO_TARGET_DIR=target/remapped cargo build --offline --locked --release \
  -p soul-wasm --target wasm32-unknown-unknown
shasum -a 256 target/remapped/wasm32-unknown-unknown/release/soul_wasm.wasm
unset CARGO_ENCODED_RUSTFLAGS
```

To examine linkage, use the same mappings and replace `cargo build` with `cargo rustc`, adding `-- -C link-arg=-Map=target/wasm-link.map` at the end in a scratch checkout. Inspect paths before sharing a map. Recheck the final digest, decoded HTML payload, notices and source correspondence after any change. Ordinary development builds can retain machine-specific paths.

## Distribution boundary

Keep these notices, the upstream texts, the [first-party license](LICENSE), the precise Engine sources, lockfile, build instructions and demo sources together when preparing the offline kit. A detached HTML file or a different executable needs its own delivery review. Rust, Cargo, the host linker, Python, Node and the browser are separately installed tools. The source kits do not include their executable distributions. The module does include compiled runtime code as described above. This record covers the identified build and does not certify a different build or grant blanket redistribution clearance.
