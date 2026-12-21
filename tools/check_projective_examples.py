"""Run both exact projective example pairs from a fresh offline build."""
import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = {
    "calibrated-roster": "soul_portable_calibrated_roster",
    "projective-transfer": "soul_portable_projective_transfer",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifacts", type=Path, help="optional empty directory for the two verified Wasm modules")
    options = parser.parse_args()
    if options.artifacts is not None:
        options.artifacts = options.artifacts.resolve(strict=True)
        if not options.artifacts.is_dir() or any(options.artifacts.iterdir()):
            parser.error("--artifacts must be an existing empty directory")
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    mappings = [f"--remap-path-prefix={sysroot}=/rust-toolchain", f"--remap-path-prefix={ROOT}=/soul-engine"]
    with TemporaryDirectory(prefix="soul-projective-") as temporary:
        scratch = Path(temporary)
        for name, module in EXAMPLES.items():
            example = ROOT / "examples" / name
            target = scratch / name
            native = target / "release" / ("native.exe" if os.name == "nt" else "native")
            wasm = target / "wasm32-unknown-unknown" / "release" / (module + ".wasm")
            raw = scratch / (name + ".json")
            env = {
                **os.environ,
                "CARGO_HOME": str(scratch / "cargo"),
                "CARGO_NET_OFFLINE": "true",
                "CARGO_TARGET_DIR": str(target),
                "CARGO_INCREMENTAL": "0",
                "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(mappings),
            }
            build = ["cargo", "build", "--offline", "--locked", "--release"]
            subprocess.run([*build, "--bin", "native"], cwd=example, env=env, check=True)
            with raw.open("wb") as output:
                subprocess.run([native], cwd=example, env=env, stdout=output, check=True)
            subprocess.run(
                [*build, "--lib", "--target", "wasm32-unknown-unknown"],
                cwd=example, env=env, check=True,
            )
            completed = subprocess.run(
                ["node", "verify.mjs", raw, wasm],
                cwd=example, env=env, capture_output=True, text=True, check=True,
            )
            # The transfer verifier includes the full exact receipt. Keep the
            # public command output small; verification still compares all words.
            grade = json.loads(completed.stdout)
            if options.artifacts is not None:
                module_bytes = wasm.read_bytes()
                if any(path in module_bytes for path in (str(ROOT).encode(), b"/Users/", b"/home/")):
                    raise RuntimeError(f"Unremapped local path in {name}")
                shutil.copyfile(wasm, options.artifacts / (name + "-example.wasm"))
            if name == "projective-transfer":
                print(name, json.dumps({key: grade[key] for key in ("status", "recordCount", "wordCount", "exactNativeWasmParity")}, sort_keys=True))
            else:
                print(name, json.dumps(grade, sort_keys=True))


if __name__ == "__main__":
    main()
