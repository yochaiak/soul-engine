![SOUL Engine · Four measured points and a conditional prediction of 13/9](docs/brand/banner.svg)

# SOUL Engine

[Public roadmap](https://github.com/yochaiak/soul-research/issues/7) · [Stable Engine 0.4.0](https://github.com/yochaiak/soul-engine/releases/tag/v0.4.0) · [Compatibility](https://github.com/yochaiak/soul-engine/blob/v0.4.0/COMPATIBILITY.md)

[Try the experiment](https://yochaiak.github.io/soul-research/#experiment) · [Live lab](https://yochaiak.github.io/soul-research/soul-demo.html) · [Historical Engine 0.1.0](https://github.com/yochaiak/soul-engine/releases/tag/v0.1.0) · [SOUL Research](https://github.com/yochaiak/soul-research)

**0.4.0** adds exact laws with exceptions. A law can be reported although a few rows break it, with the rows that disagree and a proof that no other law fits as well, or a plain statement that this could not be proven. [Guide and limits](docs/EXCEPTIONS.md) · [Install and run offline](docs/QUICKSTART.md)

**0.5.0 candidate** finds the exact law behind rounded percentages, rates and averages. It names the rows that disagree and proves whether other weights on the chosen step fit as well, or says that it could not. In a confirming run on 61 new public tables it proved 96 of 149 rules that publishers state for their own columns. RANSAC finds the same weights and cannot prove them. [Guide and limits](docs/ROUNDING.md) · [Study](docs/ROUNDING-STUDY.md) · [Candidate notes](docs/0.5.0-candidate.md) · [Changelog](CHANGELOG.md)

**0.3.2** improves the scoped Rust and JavaScript/WebAssembly host examples. The hosts can recover an approved staged generation and reproduce the same verified batch preview. The release retains the SULK v1 envelope and the legacy four-byte interaction profile. [Install and run offline](docs/QUICKSTART.md) · [Scoped transfer](core/AUTHORIZED-TRANSFER.md)

**Build a program that can say “I don’t know.”** Give one Rust learner four observations and it can return an exact fraction. Give another learner one reading from a switch panel and it withholds the next answer. The source shows precisely what each learner is allowed to infer.

[Run a client](docs/QUICKSTART.md) · [Replay scoped host recovery](docs/QUICKSTART.md#verify-scoped-host-recovery) · [Explore the API](docs/API.md) · [Read the transfer mechanism](docs/TRANSFER.md) · [Work on a first task](CONTRIBUTING.md) · [Sponsor on GitHub](https://github.com/sponsors/yochaiak)

Yochai Akoka created SOUL to investigate whether intelligence can emerge from mathematics alone. This portable library and **SOUL Research** formed the first release. **[SOULDEX](https://github.com/yochaiak/souldex-public)** is published separately. Its Desktop application contains its own pinned copy, derived from Engine 0.1.0. Research and Engine welcome independent checks and contributions.

**SOUL Engine · Portable Rust inference by Yochai Akoka.** Use the official source archive and its [artifact verification instructions](RELEASE.md#verify-the-040-source-and-wasm). Similarly named registry packages are unrelated to this release. This Engine runs the four-byte profile and the scoped Rust exchange. In the separate Research kit, open `questions.html` to inspect archived Cycle 13 inquiry procedures. Their observation savings and higher total CPU are research results outside the portable API. Exact bilingual Word arithmetic in SOULDEX is conventional application code.

## A first result without a registry

Use Rust, Cargo and a host linker. From the extracted `soul-engine` directory, run

```sh
cargo run --locked --offline --manifest-path examples/embed/Cargo.toml
```

```text
x = -2 gives 13/9
Observed 0 = 1. Unseen 1 withheld. Duplicate rejected.
```

The [complete client](examples/embed/src/main.rs) imports `soul_runtime` from a [local path](examples/embed/Cargo.toml). Four points fit **y = 1 + x²/9** in the supplied family of polynomials of degree at most two. A different family could give a different value between those points.

For the second line, two possible explanations of the observed switch setting still disagree about the unseen setting. The client checks for `UNKNOWN` and handles a duplicate. In your own code, catch rejected inputs before updating application state.

## Load the published Wasm from JavaScript

The [offline JavaScript example](examples/legacy-wasm/README.md) runs a caller-provided `soul_wasm.wasm` in Node or a browser without a package install. It checks the interface, keeps each learner separate and distinguishes withheld predictions from refused operations.

The [scoped WebAssembly example](examples/scoped-wasm/README.md) builds an optional module for the Rust scoped transfer API. A JavaScript host can import and revoke explicitly authorized transfers and inspect where a conditional prediction came from.

## Transfer four bytes between native processes

The [terminal walkthrough](docs/TRANSFER.md) uses Python 3.11+ to coordinate separate copies of the compiled program.

```sh
cargo build --locked --offline --release -p soul-cli
python3 -B examples/transfer.py target/release/soul
```

The [small teaching example](examples/transfer.py) runs separate native learners. It shows 29 settings chosen for a simple explanation, leaving 99 hidden. You can inspect the exact message each learner receives.

```text
Profile 01070906   |   29 observed   |   99 hidden
Run          Correct   Wrong   Withheld
Original           0       0         99
Imported          99       0          0
Restored           0       0         99
Donor             99       0          0
Cold               0       0         99
```

The last byte says which group sizes occurred. It leaves the learner to infer which switches are involved. The choice of a relevant donor supplies real information.

| Separate native studies | Imported | Ordinary solver given both possible families | Ordinary solver given the same profile |
| --- | ---: | ---: | ---: |
| [64 random observations](docs/COMPANION.md) | 255/256 | 255/256 | 255/256 |
| [32 random observations](docs/COMPANION.md) | 95/256 | 32/256 | 95/256 |

Each score counts panels with every hidden answer correct. The second study was designed after the first. All 63 extra complete solutions at the lower budget involved pairs. On a separate reversal challenge, the original learner solved all eight tasks and the imported learner solved none.

## Change a point and watch the command refuse it

```sh
target/release/soul discover 1 -2 < examples/quadratic.txt
```

At the requested inputs the conditional answers are **10/9** and **13/9**. Try `target/release/soul discover < examples/refusal.txt`. Changing the last observation makes the relationship inconsistent. Expect exit code 1 and `observation refused: Inconsistent`. A caller should treat this as a failed inference.

The [Rust library](core/README.md) also supports exact affine inference, candidate key verification and bounded WEAK replay. The library is `no_std`, forbids unsafe Rust and keeps fixed-size state. The native command and [WebAssembly adapter](contracts/wasm-1.md) expose different interfaces. No application state, access rights or scoring code enter the library.

![The shared Engine supplies Research and SOULDEX as separate consumers](docs/brand/architecture.svg)

## What the later audit changes

In the first design a single lesson showed the whole family. Knowing that the recipient always had the opposite family revealed the same information. In a separate test with independent histories, transfer solved 81/256 matched tasks and 0/256 under a family switch, with 642 wrong switched answers. An ordinary learner with the known degree bound reproduced every ninth-lesson prediction using fewer source readings. [Find the complete audit and errors](docs/COMPANION.md).

## Verify a change

```sh
python3 -B tools/check.py
```

This uses a temporary Cargo home and installation. Add `--wasm` to compare the native and WebAssembly learners with an independent calculation. See [platform prerequisites](PORTABILITY.md), [version boundaries](COMPATIBILITY.md) and [source history](docs/SOUL-RUNTIME.md).

**First contribution idea.** Try the [two input files](examples) with a colleague. If the difference between withholding a prediction and rejecting an inconsistent input is unclear, [propose a message and a test](CONTRIBUTING.md). Independent comparisons and negative results are welcome. [Read how decisions are made](GOVERNANCE.md).

Code is licensed under [AGPL-3.0-only](LICENSE). See [notices](THIRD_PARTY_NOTICES.md), [contributing](CONTRIBUTING.md), [security](SECURITY.md) and [support](SUPPORT.md). To report a discrepancy, include the smallest synthetic input, what you expected, the exact command and your toolchain version.

## Keep SOUL independent

I’m Yochai Akoka. I maintain SOUL independently so you can run a small example offline, trace an answer or port the runtime. Sponsorship gives me time for that work. The code and evidence are open to everyone.

[Monthly support](https://github.com/sponsors/yochaiak?frequency=recurring) · [Give once](https://github.com/sponsors/yochaiak?frequency=one-time) · [Sponsor as an organization](https://yochaiak.github.io/soul-research/support.html#organization) · [How support helps](https://yochaiak.github.io/soul-research/support.html)
