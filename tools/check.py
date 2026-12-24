"""Check the source kit with a temporary Cargo home, build and installation."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / 'examples'
FLAGS = ['--locked', '--offline']


def check(path, wasm):
    environment = dict(os.environ, CARGO_HOME=str(path / 'cargo'),
                       CARGO_TARGET_DIR=str(path / 'target'), CARGO_NET_OFFLINE='true')

    def run(*args, **kwargs):
        return subprocess.run(args, cwd=ROOT, env=environment, text=True, check=True, **kwargs)

    metadata = json.loads(run('cargo', 'metadata', *FLAGS, '--format-version', '1',
                              capture_output=True).stdout)
    names = {item['name'] for item in metadata['packages']}
    if names != {'soul-runtime', 'soul-cli', 'soul-wasm'} or len(metadata['packages']) != 3:
        raise RuntimeError(f'Unexpected packages {names}')
    for item in metadata['packages']:
        manifest = Path(item['manifest_path']).resolve()
        if item['source'] is not None or not manifest.is_relative_to(ROOT):
            raise RuntimeError(f'Nonlocal source {manifest}')

    run('cargo', 'test', *FLAGS, '--workspace')
    run('cargo', 'test', *FLAGS, '--manifest-path', EXAMPLES / 'scoped-host' / 'Cargo.toml')
    run('cargo', 'run', *FLAGS, '-p', 'soul-runtime', '--example',
        'projective_calibration_workload', '--', '32', 'revised', '1')
    for name in ('debt_to_the_penny', 'census_change'):
        run('cargo', 'run', *FLAGS, '-p', 'soul-runtime', '--example', name)
    run('cargo', 'install', *FLAGS, '--path', 'cli', '--root', path / 'install')
    binary = path / 'install' / 'bin' / ('soul.exe' if os.name == 'nt' else 'soul')

    def example(args, data, expected='', refusal=''):
        result = subprocess.run([binary, *args], cwd=path, env=environment, text=True,
                                capture_output=True, input=data, timeout=15)
        if (result.returncode != int(bool(refusal)) or
                result.stdout.strip() != expected or result.stderr.strip() != refusal):
            raise RuntimeError(f'Unexpected response for {args} {result!r}')

    def read(filename):
        return (EXAMPLES / filename).read_text(encoding='utf8')

    example(['affine', '-2', '8'], read('affine.txt'), 'y = (1*x + 5)/3\n-2 -> 1/1\n8 -> 13/3')
    example(['discover', '1', '-2'], read('quadratic.txt'),
            'degree 2: y = (1*x*x + 0*x + 9)/9\n1 -> 10/9\n-2 -> 13/9')
    example(['discover'], read('refusal.txt'), refusal='observation refused: Inconsistent')
    example(['affine'], '01 2\n', refusal='expected a canonical signed integer')
    example(['affine'], '170141183460469231731687303715884105727 1\n',
            refusal='observation refused: Overflow')
    example(['discover'], '0 1\n1 2\n2 5\n', refusal='no exact relation established: Insufficient')
    example(['relate'], read('keys.tsv'), 'column 1 <-> column 2 on 3 rows (2 candidates checked)')
    example(['relate'], read('keys.tsv').replace('1\tA2', '2\tA2'),
            refusal='no unique relation established: Ambiguous')
    run(sys.executable, '-B', EXAMPLES / 'transfer.py', binary)
    print('Native source install, numerical fixtures and transfer replay passed.', flush=True)
    if wasm:
        run('cargo', 'build', *FLAGS, '--release', '-p', 'soul-cli')
        run('cargo', 'build', *FLAGS, '--release', '-p', 'soul-wasm',
            '--target', 'wasm32-unknown-unknown')
        run('node', 'wasm/tests/parity.mjs')
        run('node', EXAMPLES / 'legacy-wasm' / 'verify.mjs',
            path / 'target/wasm32-unknown-unknown/release/soul_wasm.wasm')
        run('cargo', 'build', *FLAGS, '--release', '--manifest-path',
            EXAMPLES / 'scoped-wasm' / 'Cargo.toml', '--target', 'wasm32-unknown-unknown')
        scoped_wasm = path / 'target/wasm32-unknown-unknown/release/soul_portable_scoped_transfer.wasm'
        run('node', EXAMPLES / 'scoped-wasm' / 'verify.mjs', scoped_wasm)
        run('cargo', 'build', *FLAGS, '--manifest-path', EXAMPLES / 'scoped-host' / 'Cargo.toml')
        scoped_host = path / 'target' / 'debug' / (
            'soul-scoped-host.exe' if os.name == 'nt' else 'soul-scoped-host')
        run('node', EXAMPLES / 'scoped-host' / 'verify.mjs', scoped_host, scoped_wasm)
    else:
        print('Wasm parity was not requested. Use --wasm to check it.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--wasm', action='store_true', help='Also build and compare the Wasm adapter')
    options = parser.parse_args()
    with TemporaryDirectory(prefix='soul-check-') as temporary:
        check(Path(temporary), options.wasm)
