#!/usr/bin/env bash
# Verify an extracted distribution using a separately verified 0.1.0 baseline.
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo 'usage: check-source-release.sh EXTRACTED_SOURCE BASELINE_DIR EMPTY_RESULTS_DIR' >&2
  exit 2
fi

source_root=$(cd "$1" && pwd -P)
baseline=$(cd "$2" && pwd -P)
results=$(cd "$3" && pwd -P)
test ! -e "$source_root/.git"
test -z "$(ls -A "$results")"
export CARGO_HOME="$results/cargo"
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0
unset CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

cd "$baseline"
cat <<'SUMS' | shasum -a 256 -c -
229f7fd9f81ba2415312cc9a653e359a542773775d3fdc691c62de2a7bb63679  SOURCE.tar.gz
eb4e064bab53b4ad26c4e6d415eb7379393f8d7ac9f288d71c84e4b328a027b7  soul_wasm.wasm
SUMS
mkdir "$results/baseline"
tar -xzf SOURCE.tar.gz -C "$results/baseline"

cd "$source_root"
uname -sm
rustc -vV
node --version
python3 --version
python3 -B tools/check.py --wasm
python3 -IBS tools/check_scoped_compatibility.py "$baseline/SOUL-Engine-0.2.0-SOURCE.tar.gz"
python3 -IBS tools/check_scoped_compatibility.py "$baseline/SOUL-Engine-0.3.0-SOURCE.tar.gz"
cargo run --locked --offline --manifest-path examples/embed/Cargo.toml
cargo install --locked --offline --path cli --root "$results/install" --no-track
cargo build --locked --offline --release --bin soul \
  --manifest-path "$results/baseline/soul-engine/Cargo.toml" --target-dir "$results/baseline-target"
python3 -B tools/build_wasm.py
wasm=target/remapped/wasm32-unknown-unknown/release/soul_wasm.wasm
cmp "$baseline/soul_wasm.wasm" "$wasm"
node tools/check_legacy_compatibility.mjs \
  "$results/baseline-target/release/soul" "$results/install/bin/soul" \
  "$baseline/soul_wasm.wasm" "$wasm" "$results/baseline/soul-engine"
cp "$wasm" "$results/soul_wasm.wasm"
python3 -B tools/build_wasm.py --scoped-transfer
scoped=target/remapped-scoped-wasm/wasm32-unknown-unknown/release/soul_portable_scoped_transfer.wasm
node examples/scoped-wasm/verify.mjs "$scoped"
cp "$scoped" "$results/soul_scoped_wasm.wasm"
python3 -IBS examples/host-migration/check_migration.py \
  "$results/baseline-target/release/soul" "$results/install/bin/soul"
cargo run --locked --offline -p soul-runtime --example projective_segment
python3 -B tools/check_projective_examples.py
python3 -B tools/build_wasm.py --projective-segment
node examples/projective-segment/verify.mjs \
  target/remapped-projective-segment/wasm32-unknown-unknown/release/soul_portable_projective_segment.wasm
