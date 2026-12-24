# Releasing SOUL Engine

`CHECKS.json` in the releases 0.3.1 to 0.5.0 names the source commit by an earlier number of the same contents. The release tags lead to the present commits.

The run links in `CHECKS.json` of 0.2.0 to 0.5.0 belong to an earlier copy of this repository. The same files were checked again on 24 December 2026, and the release notes link to those runs.

## Verify the 0.5.0 source and Wasm

Download all six assets from the [official 0.5.0 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.5.0) into an empty directory. The same public downloads are available without signing in.

```sh
(
  set -e
  base=https://github.com/yochaiak/soul-engine/releases/download/v0.5.0
  for asset in SOUL-Engine-0.5.0-SOURCE.tar.gz soul_wasm.wasm soul_scoped_wasm.wasm SHA256SUMS SOURCE-FILES.json CHECKS.json
  do
    curl -q --no-netrc -fsSL "$base/$asset" -o "$asset"
  done
  printf '%s  SHA256SUMS\n' '817de5ac4edf91fa0cfad45d2dabde6d156160b1eefa81c48f56ab710bc43749' | shasum -a 256 -c -
  shasum -a 256 -c SHA256SUMS
)
```

With GNU coreutils, use `sha256sum -c` in place of `shasum -a 256 -c`. The checksum list is unsigned. Confirm its digest through a separately authenticated channel when publisher identity is required. After the checks pass, follow the [offline installation steps](docs/QUICKSTART.md).

The published archive comes from [tag `v0.5.0`](https://github.com/yochaiak/soul-engine/tree/v0.5.0) at commit `e7bd7885fcd0daee0dfdd12d2f4ccf8feff6212a`, which [PR #46](https://github.com/yochaiak/soul-engine/pull/46) merged. Pages inside that archive still call 0.5.0 a candidate. `CHECKS.json` identifies the exact source commit and the receiver runs.

## Verify the 0.4.0 source and Wasm

Download all six assets from the [official 0.4.0 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.4.0) into an empty directory. The same public downloads are available without signing in.

```sh
(
  set -e
  base=https://github.com/yochaiak/soul-engine/releases/download/v0.4.0
  for asset in SOUL-Engine-0.4.0-SOURCE.tar.gz soul_wasm.wasm soul_scoped_wasm.wasm SHA256SUMS SOURCE-FILES.json CHECKS.json
  do
    curl -q --no-netrc -fsSL "$base/$asset" -o "$asset"
  done
  printf '%s  SHA256SUMS\n' '94ae8c4306de90d271e0a05898cec0d6cfa0b4de6103349e0c459ba54dfe8a57' | shasum -a 256 -c -
  shasum -a 256 -c SHA256SUMS
)
```

With GNU coreutils, use `sha256sum -c` in place of `shasum -a 256 -c`. The checksum list is unsigned. Confirm its digest through a separately authenticated channel when publisher identity is required. After the checks pass, follow the [offline installation steps](docs/QUICKSTART.md).

The published archive comes from [tag `v0.4.0`](https://github.com/yochaiak/soul-engine/tree/v0.4.0) at commit `25af4ba8cb16fe8763fb94ad4fd4ebf06ae186fb`, which [PR #42](https://github.com/yochaiak/soul-engine/pull/42) merged. Pages inside that archive still call 0.4.0 a candidate. `CHECKS.json` identifies the exact source commit and the receiver runs.

## Verify the 0.3.2 source and Wasm

Download all six assets from the [official 0.3.2 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.2) into an empty directory. The same public downloads are available without signing in.

```sh
(
  set -e
  base=https://github.com/yochaiak/soul-engine/releases/download/v0.3.2
  for asset in SOUL-Engine-0.3.2-SOURCE.tar.gz soul_wasm.wasm soul_scoped_wasm.wasm SHA256SUMS SOURCE-FILES.json CHECKS.json
  do
    curl -q --no-netrc -fsSL "$base/$asset" -o "$asset"
  done
  printf '%s  SHA256SUMS\n' 'dd2ad656a587be6a2f04a1827f8b2dedc0fc1ef49cfc205a3ac50d02df50e4f0' | shasum -a 256 -c -
  shasum -a 256 -c SHA256SUMS
)
```

With GNU coreutils, use `sha256sum -c` in place of `shasum -a 256 -c`. The checksum list is unsigned. Confirm its digest through a separately authenticated channel when publisher identity is required. After the checks pass, follow the [offline installation and scoped-host steps](docs/QUICKSTART.md).

The published archive comes from [tag `v0.3.2`](https://github.com/yochaiak/soul-engine/tree/v0.3.2) at commit `3aeeee3747aebc7227fba9a6dff0f999968688dc`. The tagged source recorded in [PR #37](https://github.com/yochaiak/soul-engine/pull/37) branches from default-branch commit `77806c26`. Use the pinned archive or tag to build the released version. `CHECKS.json` identifies the exact source commit and verified receiver runs. [Signed-out verification](https://github.com/yochaiak/soul-engine/issues/38)

## Verify the 0.3.1 source and Wasm

Retrieve `SOUL-Engine-0.3.1-SOURCE.tar.gz`, `soul_wasm.wasm`, `soul_scoped_wasm.wasm`, `SHA256SUMS`, `SOURCE-FILES.json` and `CHECKS.json` from the [official 0.3.1 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.1). Check them with `shasum -a 256 -c SHA256SUMS` or `sha256sum -c SHA256SUMS`. The unsigned digest list is a checksum record. Use a separately authenticated digest if your workflow requires independent publisher authentication.

The source archive stays self-contained. The legacy `soul_wasm.wasm` reproduces the 0.1.0 module. The separate `soul_scoped_wasm.wasm` is for hosts using the [scoped JavaScript example](examples/scoped-wasm/README.md). `CHECKS.json` identifies the exact source commit, archive and executed receiver jobs.

## Verify the 0.3.0 source and Wasm

Retrieve `SOUL-Engine-0.3.0-SOURCE.tar.gz`, `soul_wasm.wasm`, `SHA256SUMS`, `SOURCE-FILES.json` and `CHECKS.json` from the [official 0.3.0 release](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.0). The source inventory lists the files inside the archive and the check record identifies the source commit and qualified builds.

On macOS use `shasum -a 256 -c SHA256SUMS`. On Linux use `sha256sum -c SHA256SUMS`. Inspect the contents with `tar -tzf SOUL-Engine-0.3.0-SOURCE.tar.gz` before extracting into an empty directory.

Checksums establish integrity against a trusted digest. Confirm the digest through a separately authenticated channel when publisher identity is required. Detached signatures and authorization records cover only the exact version and files they identify. The [signed 0.1.0 procedure](#verify-010-and-its-companion) applies to the historical release.

## Reproduce the release archive

The workflow runs the local workspace check and reports the legacy and projective WebAssembly checks separately. It has read-only repository access. The manual action also builds two source archives and compares them. Publication, deployment and any production signing take place outside this workflow.

```sh
python3.11 -B tools/check.py --wasm
git diff --exit-code HEAD
python3.11 -B tools/source_kit.py ../SOUL-Engine-0.5.0-SOURCE.tar.gz
```

Use a clean checkout of the release tag. The output path must be absent. Compare the resulting source archive digest with the release digest and run the offline installation and examples from a separate extraction of the delivered archive. Production signing belongs to the maintainer. Preserve the exact source archive, lockfiles, notices, receipts and checks together. Never overwrite published versions. Withdraw an affected version, identify the bad digest, describe the safe action and publish a distinct corrected version.

The manual Source distribution receiver workflow sends the one Linux-generated archive to native macOS ARM64, Linux ARM64 and Windows x64 jobs. macOS and Linux rebuild both distribution modules with networking disabled and compare their bytes. Windows installs the CLI using offline Cargo and runs both delivered modules in Node.

## Repeat the 0.1.0 comparison

Start at the 0.5.0 source root. Download [the published 0.1.0 source and Wasm](https://github.com/yochaiak/soul-engine/releases/tag/v0.1.0) as `../historical-0.1.0/SOURCE.tar.gz` and `../historical-0.1.0/soul_wasm.wasm`. Verify the historical source digest `229f7fd9f81ba2415312cc9a653e359a542773775d3fdc691c62de2a7bb63679` and module digest `eb4e064bab53b4ad26c4e6d415eb7379393f8d7ac9f288d71c84e4b328a027b7` before extraction. The commands use Rust 1.97.1 with `rust-src` and the `wasm32-unknown-unknown` target, Python 3.11 or newer and Node.js.

```sh
historical=../historical-0.1.0
tar -xzf "$historical/SOURCE.tar.gz" -C "$historical"
cargo build --locked --offline --release --bin soul \
  --manifest-path "$historical/soul-engine/Cargo.toml" --target-dir "$historical/target"
cargo build --locked --offline --release --bin soul
python3 -B tools/build_wasm.py
wasm=target/remapped/wasm32-unknown-unknown/release/soul_wasm.wasm
cmp "$historical/soul_wasm.wasm" "$wasm"
node tools/check_legacy_compatibility.mjs "$historical/target/release/soul" \
  target/release/soul "$historical/soul_wasm.wasm" "$wasm" "$historical/soul-engine"
```

The [distribution build](THIRD_PARTY_NOTICES.md) remaps source paths. The replay checks numerical output, the Wasm ABI and accepted and refused handoffs through separate instances. [Run the optional projective checks separately](docs/0.2.0-rc.2.md#build-and-verify-offline).

## Repeat the scoped 0.2.0 comparison

Download the published [0.2.0 source archive](https://github.com/yochaiak/soul-engine/releases/download/v0.2.0/SOUL-Engine-0.2.0-SOURCE.tar.gz). From the extracted 0.5.0 source root, run:

```sh
python3 -IBS tools/check_scoped_compatibility.py /path/to/SOUL-Engine-0.2.0-SOURCE.tar.gz
python3 -IBS tools/check_scoped_compatibility.py /path/to/SOUL-Engine-0.3.0-SOURCE.tar.gz
```

The checker accepts only the pinned 0.2.0 and [0.3.0 source archives](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.0). It builds the same scoped transfer fixture against each release in temporary local directories. The 0.2.0 archive predates the fixture. Each direction exercises three fresh processes, exact wire bytes, refusal without mutation, scoped revocation and recovery under a newer approved generation. The host fixture persists the floor in a disposable trusted directory.

## Maintenance

Read [security guidance](SECURITY.md) before sharing a report. Review grouped updates and changes to CI permissions with the same care as release code. If the current signer or distribution host becomes suspect, stop relying on it until the recovery authority authenticates the replacement on an independent channel.

## Verify 0.1.0 and its companion

Retrieve the named assets from [SOUL Engine](https://github.com/yochaiak/soul-engine/releases/tag/v0.1.0) and [SOUL Research](https://github.com/yochaiak/soul-research/releases/tag/v0.1.0). Save each set in a separate directory named for the project under `signed/`. Keep the two host-generated source links outside these directories. For each project, put `AUTHORIZATION.json` and `AUTHORIZATION.json.sig` in its own directory under `policies/`. Obtain the two trusted recovery public keys and latest authorization digests through a separate authenticated channel. Use the files `public/soul-engine-root.pub` and `public/soul-research-root.pub`. Verify the tool itself independently before running it.

With Python 3.11 and OpenSSH, repeat this check in the parent directory for each project. The example sets the product for SOUL Engine. Set `PIN` to that project's independently confirmed SHA-256 of AUTHORIZATION.json.

~~~sh
project=soul-engine
python3.11 -IBS tools/release.py verify "signed/$project" --root "public/$project-root.pub" --policy "policies/$project" --pin "$PIN" --product "$project" --version 0.1.0 --sequence 1 --epoch 1
~~~

Use independently authenticated copies of both release guides. Compare each verified `PAIR.json` with its companion. Both must list the same two source digests and two ZIP digests. `SOURCE.tar.gz` in each release corresponds to its named project tarball. Check only the original 406-file site ZIP against the verified `SITE-FILES.json`. Later [research editions](https://yochaiak.github.io/soul-research/docs/site-record.md.html) have separate inventories. Stop if the verification fails, trust has expired or either product, version or source differs.
