"""Exercise recovery with independently calculated native replay outputs."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def fixture():
    def pair(row):
        return int(bool(row & 1) ^ (row & 6 == 6))

    def triple(row):
        return int(bool(row & 1) ^ (row & 14 == 14))

    records, expected = [], []
    for ident, profile, weights, law in (
        ("pair-parity", "01070906", (0, 1, 2), pair),
        ("triple-parity", "0107090a", (0, 1, 3), triple),
    ):
        rows = [[row, law(row)] for row in range(128) if row.bit_count() in weights]
        records.append({"id": ident, "profile": profile, "observations": rows})
        bits = "".join(str(law(row)) for row in range(128))
        expected.append({"id": ident, "prediction": f"{len(rows)} {bits}",
                         "refused": True, "replayed_after_reset": True})
    original = (json.dumps({"version": 1, "records": records}, indent=2) + "\n").encode()
    return original, expected


def verify(previous, candidate):
    original, expected = fixture()
    with TemporaryDirectory(prefix="soul-host-recovery-") as directory:
        store = Path(directory)
        active, pending, backup = (store / name for name in (
            "active.json", "active.pending", "last-v1.json",
        ))
        active.write_bytes(original)

        def run(operation, engine, *args, status=0, diagnostic=None, expected_replay=expected):
            result = subprocess.run([sys.executable, "-I", "-B", "-S", HERE / "host_store.py",
                                     operation, "--store", store, "--engine", engine, *args],
                                    text=True, capture_output=True, timeout=15)
            require(result.returncode == status,
                    f"{operation}: expected exit {status}, got {result.returncode}. {result.stderr}")
            if status == 0:
                require(json.loads(result.stdout) == expected_replay, f"{operation}: oracle mismatch")
                require(not result.stderr, f"{operation}: unexpected diagnostics")
            else:
                require(not result.stdout, f"{operation}: published a result after failure")
                if diagnostic is not None:
                    require(diagnostic in result.stderr, f"{operation}: unexpected diagnostic. {result.stderr}")

        prior = ("--previous-engine", previous)
        run("replay", previous)
        run("replay", candidate)
        run("upgrade", Path("/usr/bin/false"), *prior, status=1)
        require(active.read_bytes() == original and not backup.exists() and not pending.exists(),
                "failed candidate changed the authoritative store")

        run("upgrade", candidate, *prior, "--stop-after-stage", status=74)
        require(active.read_bytes() == backup.read_bytes() == original, "lost the legacy store")
        proposed = pending.read_bytes()
        require(json.loads(proposed)["version"] == 2, "missing prepared v2")

        for residue in (proposed, b'{"version":2', b'{"version":900,"records":[]}'):
            pending.write_bytes(residue)
            run("replay", previous)
            run("replay", candidate)
            require(active.read_bytes() == original, "replay changed active bytes")
        run("upgrade", candidate, *prior)
        require(active.read_bytes() == proposed and not pending.exists(), "retry did not publish v2")
        run("upgrade", candidate, *prior)
        require(active.read_bytes() == proposed and not pending.exists(), "upgrade was not idempotent")
        run("replay", candidate)
        run("rollback", previous)
        require(active.read_bytes() == original and not pending.exists(), "rollback changed v1 bytes")
        run("replay", previous)
        for invalid in (b'{"version":', b'{"version":900,"records":[]}',
                        b'{"version":1,"version":2,"records":[]}'):
            active.write_bytes(invalid)
            run("replay", candidate, status=1)
            run("upgrade", candidate, *prior, status=1)
            require(active.read_bytes() == invalid and backup.read_bytes() == original,
                    "failed check modified active or backup")
        active.unlink()
        pending.write_bytes(proposed)
        missing = "active.json is missing"
        run("replay", candidate, status=1, diagnostic=missing)
        run("upgrade", candidate, *prior, status=1, diagnostic=missing)
        run("rollback", previous, status=1, diagnostic=missing)
        require(not active.exists() and backup.read_bytes() == original and pending.read_bytes() == proposed,
                "missing active record led to an unrequested recovery")
        active.write_bytes(original)
        run("upgrade", candidate, *prior)
        run("rollback", previous)
        require(active.read_bytes() == original, "second recovery changed v1 bytes")

        newer = json.loads(proposed)
        newer["records"][0]["observations"].append([127, 0])
        newer_bytes = json.dumps(newer).encode()
        active.write_bytes(newer_bytes)
        run("rollback", previous, status=1, diagnostic="backup does not describe the current records")
        require(active.read_bytes() == newer_bytes and backup.read_bytes() == original and not pending.exists(),
                "refused rollback modified a newer record")

        panel = {"id": "observation-limit", "profile": "01070902",
                 "observations": [[x, x & 1] for x in range(64)]}
        active.write_bytes(json.dumps({"version": 1, "records": [panel]}).encode())
        # The first 64 settings never vary switch 6, so the other half is withheld.
        expected_limit = [{"id": panel["id"], "prediction": "7 " + "01" * 32 + "?" * 64,
                           "refused": True, "replayed_after_reset": True}]
        run("replay", previous, expected_replay=expected_limit)
        run("replay", candidate, expected_replay=expected_limit)
        panel["observations"].append([64, 0])
        oversized = json.dumps({"version": 1, "records": [panel]}).encode()
        active.write_bytes(oversized)
        run("upgrade", candidate, *prior, status=1, diagnostic="each record requires 1 to 64 observations")
        require(active.read_bytes() == oversized and backup.read_bytes() == original and not pending.exists(),
                "observation limit failure modified the store")

    def digest(raw):
        return sha256(raw).hexdigest()

    return {
        "result": "pass",
        "panels": 2,
        "observations": sum(len(r["observations"]) for r in json.loads(original)["records"]),
        "exact_predictions_per_replay": 256,
        "previous_binary_sha256": digest(previous.read_bytes()),
        "candidate_binary_sha256": digest(candidate.read_bytes()),
        "legacy_fixture_sha256": digest(original),
        "migrated_fixture_sha256": digest(proposed),
        "guards": ["failed-engine", "interruption", "uncommitted-complete-stage", "truncated-stage",
                   "unknown-staged-version", "retry", "idempotence", "exact-rollback",
                   "invalid-active", "duplicate-member", "missing-active", "repeat",
                   "newer-record-rollback-refusal", "observation-limit"],
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    print(json.dumps(verify(args.previous.resolve(strict=True), args.candidate.resolve(strict=True)),
                     indent=2, sort_keys=True))
