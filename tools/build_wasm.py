"""Build the distribution module with a reproducible virtual source root."""
from pathlib import Path
import hashlib
import os
import subprocess

root=Path(__file__).resolve().parents[1]
target=root/'target/remapped'
sysroot=subprocess.check_output(['rustc','--print','sysroot'],text=True).strip()
flags=[f'--remap-path-prefix={sysroot}=/rust-toolchain', f'--remap-path-prefix={root}=/soul-engine']
env=dict(os.environ,CARGO_TARGET_DIR=str(target),CARGO_ENCODED_RUSTFLAGS=chr(31).join(flags))
subprocess.run(['cargo','build','--locked','--offline','--release','-p','soul-wasm','--target','wasm32-unknown-unknown'],env=env,cwd=root,check=True)
m=target/'wasm32-unknown-unknown/release/soul_wasm.wasm'
data=m.read_bytes()
if any(token in data for token in [b'/Users/', b'/home/', b'\\Users\\', str(root).encode()]):
    raise SystemExit('Local path in distribution build')
print(m.relative_to(root),len(data),hashlib.sha256(data).hexdigest())
