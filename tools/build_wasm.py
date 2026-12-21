"""Build the distribution module with a reproducible virtual source root."""
import argparse
from pathlib import Path
import hashlib
import os
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--projective-segment', action='store_true', help='build the separate segment example')
    modes.add_argument('--scoped-transfer', action='store_true', help='build the separate SULK transfer example')
    options = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    if options.projective_segment:
        target = root / 'target/remapped-projective-segment'
        package = ['--manifest-path', 'examples/projective-segment/Cargo.toml', '--lib']
        module = 'soul_portable_projective_segment.wasm'
    elif options.scoped_transfer:
        target = root / 'target/remapped-scoped-wasm'
        package = ['--manifest-path', 'examples/scoped-wasm/Cargo.toml', '--lib']
        module = 'soul_portable_scoped_transfer.wasm'
    else:
        target = root / 'target/remapped'
        package = ['-p', 'soul-wasm']
        module = 'soul_wasm.wasm'

    sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
    if not (sysroot / 'lib/rustlib/src/rust/library/std/src/lib.rs').is_file():
        raise SystemExit('Install rust-src for the active Rust toolchain before building distribution Wasm.')
    flags = [f'--remap-path-prefix={sysroot}=/rust-toolchain', f'--remap-path-prefix={root}=/soul-engine']
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_ENCODED_RUSTFLAGS=chr(31).join(flags))
    subprocess.run(['cargo', 'build', '--locked', '--offline', '--release', *package,
                    '--target', 'wasm32-unknown-unknown'], env=env, cwd=root, check=True)
    output = target / 'wasm32-unknown-unknown/release' / module
    data = output.read_bytes()
    if any(token in data for token in [b'/Users/', b'/home/', b'\\Users\\', str(root).encode()]):
        raise SystemExit('Local path in distribution build')
    print(output.relative_to(root), len(data), hashlib.sha256(data).hexdigest())


if __name__ == '__main__':
    main()
