"""Offline single-writer example for the published interaction-profile/1."""
import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import subprocess
import sys


def object_from_pairs(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate object member")
    return obj


def shape(value, keys):
    if type(value) is not dict or value.keys() != set(keys):
        raise ValueError("unexpected record fields")


def decode(raw):
    if len(raw) > 128_000:
        raise ValueError("store is too large for this example")
    data = json.loads(raw.decode("utf-8"), object_pairs_hook=object_from_pairs)
    shape(data, ("version", "records"))
    version = data["version"]
    if type(version) is not int or version not in (1, 2):
        raise ValueError("unsupported store version")
    if type(data["records"]) is not list or not 1 <= len(data["records"]) <= 32:
        raise ValueError("invalid record count")
    seen_ids = set()
    records = []
    for record in data["records"]:
        shape(record, ("id", "profile", "observations"))
        ident = record["id"]
        if type(ident) is not str or re.fullmatch(r"[a-z][a-z0-9-]{0,31}", ident) is None or ident in seen_ids:
            raise ValueError("invalid or repeated record id")
        seen_ids.add(ident)
        profile = record["profile"]
        if version == 2:
            shape(profile, ("format", "hex"))
            if profile["format"] != "interaction-profile/1":
                raise ValueError("unsupported Engine profile format")
            profile = profile["hex"]
        if type(profile) is not str or re.fullmatch(r"010709[0-9a-f]{2}", profile) is None:
            raise ValueError("invalid Engine profile spelling")
        mask = int(profile[-2:], 16)
        if mask == 0 or mask & 0x81:
            raise ValueError("invalid Engine profile mask")
        rows = record["observations"]
        if type(rows) is not list or not 1 <= len(rows) <= 64:
            raise ValueError("each record requires 1 to 64 observations")
        seen_rows = set()
        for row in rows:
            if type(row) is not list or len(row) != 2 or any(type(item) is not int for item in row):
                raise ValueError("expected a two-integer observation")
            setting, bit = row
            if setting not in range(128) or bit not in (0, 1) or setting in seen_rows:
                raise ValueError("invalid or repeated observation")
            seen_rows.add(setting)
        records.append({"id": ident, "profile": profile, "observations": rows})
    return version, records


def encode_v2(records):
    upgraded = [
        {**record, "profile": {"format": "interaction-profile/1", "hex": record["profile"]}}
        for record in records
    ]
    return (json.dumps({"version": 2, "records": upgraded}, separators=(",", ":")) + "\n").encode()


def run_panel(engine, record):
    observations = [f"observe {row} {bit}" for row, bit in record["observations"]]
    profile = record["profile"]
    competing = "0107090a" if profile != "0107090a" else "01070906"
    transcript = [f"import {profile}", *observations, "predict"]
    transcript += [f"import {competing}", "predict", "reset", *observations, "predict"]
    result = subprocess.run(
        [engine], input="\n".join(transcript) + "\n", text=True,
        check=True, capture_output=True, timeout=10,
    )
    outputs = result.stdout.splitlines()
    count = len(observations)
    if result.stderr or len(outputs) != len(transcript):
        raise ValueError("unexpected Engine output length or diagnostics")
    if outputs[: count + 1] != ["ok"] * (count + 1):
        raise ValueError("Engine refused the initial replay")
    first, refusal, after, reset = outputs[count + 1 : count + 5]
    if re.fullmatch(r"(?:[0-9]+|-) [01?]{128}", first) is None:
        raise ValueError("invalid prediction")
    if refusal != "error" or reset != "ok" or after != first:
        raise ValueError("refused import changed the prediction")
    if outputs[count + 5 : -1] != ["ok"] * count or outputs[-1] != first:
        raise ValueError("refused import changed selection across reset")
    return {"id": record["id"], "prediction": first, "refused": True, "replayed_after_reset": True}


def replay(engine, records):
    return [run_panel(engine, record) for record in records]


@contextmanager
def locked(directory):
    with (directory / "host.lock").open("a") as guard:
        fcntl.flock(guard, fcntl.LOCK_EX)
        yield


def sync_directory(directory):
    descriptor = os.open(directory, os.O_RDONLY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def stage(path, raw):
    path.unlink(missing_ok=True)
    with path.open("xb") as stream:
        stream.write(raw)
        stream.flush()
        os.fsync(stream.fileno())
    sync_directory(path.parent)


def promote(pending, active):
    os.replace(pending, active)
    sync_directory(active.parent)


def read_active(path):
    try:
        return path.read_bytes()
    except FileNotFoundError as exc:
        raise ValueError("active.json is missing. Restore a verified host record before retrying.") from exc


def upgrade(directory, engine, previous_engine, stop_after_stage):
    active = directory / "active.json"
    original = read_active(active)
    version, records = decode(original)
    outputs = replay(engine, records)
    if outputs != replay(previous_engine, records):
        raise ValueError("candidate replay differs from the previous Engine")
    if version == 2:
        return outputs
    proposed = encode_v2(records)
    if decode(proposed) != (2, records):
        raise ValueError("conversion changed the record inventory")
    backup = directory / "last-v1.json"
    if backup.exists():
        if backup.read_bytes() != original:
            raise ValueError("legacy backup does not match the active store")
    else:
        temporary = directory / "last-v1.pending"
        stage(temporary, original)
        promote(temporary, backup)
    pending = directory / "active.pending"
    stage(pending, proposed)
    if stop_after_stage:
        os._exit(74)
    promote(pending, active)
    return outputs


def rollback(directory, engine):
    active = directory / "active.json"
    _, current = decode(read_active(active))
    original = (directory / "last-v1.json").read_bytes()
    version, last = decode(original)
    if version != 1 or last != current:
        raise ValueError("backup does not describe the current records")
    outputs = replay(engine, last)
    pending = directory / "active.pending"
    stage(pending, original)
    promote(pending, active)
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("replay", "upgrade", "rollback"))
    parser.add_argument("--store", type=Path, required=True)
    parser.add_argument("--engine", type=Path, required=True)
    parser.add_argument("--previous-engine", type=Path)
    parser.add_argument("--stop-after-stage", action="store_true", help="reproduce a process interruption")
    args = parser.parse_args()
    if args.stop_after_stage and args.operation != "upgrade":
        parser.error("the interruption simulation requires upgrade")
    if (args.previous_engine is None) == (args.operation == "upgrade"):
        parser.error("--previous-engine is required only for upgrade")
    try:
        with locked(args.store):
            engine = args.engine.resolve(strict=True)
            if args.operation == "upgrade":
                previous = args.previous_engine.resolve(strict=True)
                result = upgrade(args.store, engine, previous, args.stop_after_stage)
            elif args.operation == "rollback":
                result = rollback(args.store, engine)
            else:
                _, records = decode(read_active(args.store / "active.json"))
                result = replay(engine, records)
        print(json.dumps(result, separators=(",", ":")))
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
