"""Run the frozen synthetic calibration batches in separate native processes."""

import argparse
import json
from pathlib import Path
import re
from statistics import median
import subprocess
import sys


SIZES = (32, 256, 2048, 8192)
SCHEDULES = ("once", "repeat", "sparse", "revised", "fresh")
MODES = ("literal", "compiled", "segment", "delta", "segment-delta", "formula-delta")
DURATIONS = ("setup_ns", "input_scan_ns", "proof_ns", "delta_check_and_compute_ns",
             "result_check_ns", "teardown_ns", "total_ns")


def run(binary, size, schedule, trials, mode=None):
    command = [binary, str(size), schedule, str(trials)]
    if mode is not None:
        command.append(mode)
    result = subprocess.check_output(command, text=True)
    header, *rows = [json.loads(line) for line in result.splitlines()]
    if header.get("fixture") != "two-stage-v1" or not rows:
        raise RuntimeError("Unexpected calibration fixture output.")
    return header, rows


def peak_process_bytes(binary, size, schedule, mode):
    command = ["/usr/bin/time"]
    if sys.platform == "darwin":
        command.append("-l")
    elif sys.platform.startswith("linux"):
        command.extend(["-f", "%M"])
    else:
        return None
    command.extend([binary, str(size), schedule, "1", mode])
    result = subprocess.run(command, capture_output=True, check=True, text=True)
    if sys.platform == "darwin":
        found = re.search(r"(?m)^\s*(\d+)\s+maximum resident set size$", result.stderr)
        if found is None:
            raise RuntimeError("Missing maximum resident set size.")
        return int(found[1])
    return int(result.stderr.strip()) * 1024


def measure(binary, trials, memory):
    fixture_runs = []
    for size in SIZES:
        for schedule in SCHEDULES:
            fixture, rows = run(binary, size, schedule, trials)
            summaries = {}
            for mode in MODES:
                samples = [r for r in rows if r["mode"] == mode]
                if len(samples) != trials:
                    raise RuntimeError(f"Missing timing trials for {mode}.")
                summaries[mode] = {key: median(row[key] for row in samples) for key in DURATIONS}
                summaries[mode].update({
                    "min_total_ns": min(row["total_ns"] for row in samples),
                    "max_total_ns": max(row["total_ns"] for row in samples),
                    **{key: samples[0][key] for key in
                       ("client_buffer_bytes", "certified", "fallback", "reused_rows", "evaluated_rows")},
                })
            fixture_runs.append({"fixture": fixture, "median": summaries, "trials": rows})
    peak = {}
    if memory:
        # Use separate, otherwise identical processes, including fixture
        # generation and the oracle buffers. These invocations are not timed
        # samples and are reported separately from retained client buffers.
        peak = {mode: peak_process_bytes(binary, SIZES[-1], "sparse", mode) for mode in MODES}
    return {"runs": fixture_runs, "rss_8192_sparse_bytes": peak, "trials_per_mode": trials}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--trials", type=int, default=9)
    parser.add_argument("--memory", action="store_true")
    opts = parser.parse_args()
    if not 1 <= opts.trials <= 50:
        parser.error("Specify 1 to 50 trials.")
    print(json.dumps(measure(opts.binary.resolve(strict=True), opts.trials, opts.memory), indent=2))
