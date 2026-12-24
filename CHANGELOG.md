# Changelog

What changed for people who use SOUL Engine. Every [release page](https://github.com/yochaiak/soul-engine/releases) names its exact source commit, files and checks. [Compatibility](COMPATIBILITY.md) explains how to upgrade and go back.

## 0.5.0 · Candidate, not published

**Added**

- `soul_runtime::rounded` finds the exact law behind rounded percentages, rates, averages and sums. It names the rows that disagree and proves whether other weights on the chosen step fit as well, or says that it could not prove it. [Guide, proofs and limits](docs/ROUNDING.md) · [Study with real tables](docs/ROUNDING-STUDY.md)
- The example `census_change` finds a wrong population figure in a public table.

**Changed**

- `robust::infer` keeps its signature and decides more tables in which most rows share an input value. It needs one entry of scratch space per row for that. Proofs of 0.4.0 stay the same, and some answers `Withheld`, `Incomplete` or `Ambiguous` become proven ones.
- `robust::Fit`, `Outcome` and `Inference` have a type parameter with a default. Code for 0.4.0 compiles unchanged, except that `let x = Outcome::NoLaw;` without any known type now needs an annotation.

The command, both WebAssembly modules and all transfer formats are unchanged.

## 0.4.0 · 23 December 2026

- Added `soul_runtime::robust`: exact laws although a few rows disagree, with those rows and a proof that no other law of the same kind fits as many. [Guide](docs/EXCEPTIONS.md)

## 0.3.2 · 22 December 2026

- The scoped Rust and JavaScript host examples can recover an approved staged generation and repeat the same verified batch preview.

## 0.3.1 · 21 December 2026

- Added a separate WebAssembly module for scoped transfer from JavaScript hosts.
- Added exact power-of-two normalization for eligible compiled projective plans.

## 0.3.0 · 21 December 2026

- Added the versioned SULK envelope for scoped transfer and revocation in Rust.

## 0.2.0 · 21 December 2026

- The library and the command install offline from a self-contained source archive.
- Added optional, experimental projective examples.

## 0.1.0 · 20 December 2026

- First release: the Rust library, the `soul` command, WebAssembly interface 1 and the four-byte `interaction-profile/1`.
