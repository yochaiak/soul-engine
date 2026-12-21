"""Compare scoped transfer and restart against published Engine 0.2.0."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[1]
ARCHIVE_SHA256 = "eb173f07451264a9a21f39ae2b3d85e74b58a5a6d21178730626ed1401d0e3ce"
FIXTURE = Path("core/tests/authorized_process_transfer.rs")


def test_binary(source, target, environment):
    build = subprocess.run(
        ["cargo", "test", "--locked", "--offline", "--no-run", "-p", "soul-runtime",
         "--test", FIXTURE.stem, "--target-dir", target, "--message-format=json"],
        cwd=source, env=environment, check=True, text=True, stdout=subprocess.PIPE,
    )
    artifacts = []
    for line in build.stdout.splitlines():
        record = json.loads(line)
        if (record["reason"] == "compiler-artifact" and record["target"]["name"] == FIXTURE.stem
                and record["profile"]["test"] and record["executable"]):
            artifacts.append(Path(record["executable"]).resolve(strict=True))
    if len(artifacts) != 1:
        raise RuntimeError(f"Expected one scoped transfer test binary, found {len(artifacts)}.")
    return artifacts[0]


def check(archive):
    with archive.open("rb") as stream:
        digest = sha256(stream.read()).hexdigest()
        if digest != ARCHIVE_SHA256:
            raise SystemExit("The historical source does not match the published 0.2.0 archive.")
        stream.seek(0)
        with TemporaryDirectory(prefix="soul-scoped-compat-") as directory:
            work = Path(directory)
            with tarfile.open(fileobj=stream, mode="r:gz") as package:
                members = package.getmembers()
                if any(not member.isfile() or not member.name.startswith("soul-engine/") for member in members):
                    raise SystemExit("Unexpected archive member.")
                package.extractall(work, filter="data")

            # Compile an identical test harness against each release's own
            # implementation. The published 0.2.0 archive predates the harness.
            historical = work / "soul-engine"
            if (historical / FIXTURE).exists():
                raise SystemExit("The historical fixture path must be absent.")
            shutil.copyfile(ROOT / FIXTURE, historical / FIXTURE)
            env = dict(os.environ, CARGO_HOME=str(work / "cargo"), CARGO_NET_OFFLINE="true",
                       CARGO_INCREMENTAL="0")
            previous = test_binary(historical, work / "old-build", env)
            current = test_binary(ROOT, work / "current-build", env)
            env["SOUL_ENGINE_TEST_AUTHORIZED_HISTORICAL_EXE"] = str(previous)
            subprocess.run([current, "--exact", "scoped_transfer_survives_process_restart"],
                           cwd=work, env=env, check=True)

    print(json.dumps({
        "check": "scoped-transfer/1-mixed-version",
        "published_baseline_sha256": digest,
        "directions": ["0.2.0-to-candidate", "candidate-to-0.2.0"],
        "fresh_processes_per_direction": 3,
        "exact_predictions_per_mixed_direction": 256,
        "includes_generation_floor_and_stale_refusal": True,
        "result": "pass",
    }, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    check(parser.parse_args().archive)
