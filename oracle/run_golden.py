#!/usr/bin/env python3
"""Generate oracle golden files (Task 4 fallback).

Runs the original's C++ midi_harness over every fixture/op combination and
writes one .input.jsonl + one .jsonl (output) per case under oracle/golden/.

Spike verdict (see notes.md): rust-anything bridge/record only accepts
language-native units (it bridged make_fixtures.py, a Python file), and cannot
record a custom C++/Qt JSONL harness. Golden files produced here are the M1
oracle; the Rust port must match them byte-for-byte.
"""
import json
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
HARNESS = os.path.join(HERE, "midi_harness")
if not os.access(HARNESS, os.X_OK):
    subprocess.run(["make", "-s", "midi_harness"], cwd=HERE, check=True)
FIXDIR = os.path.join(HERE, "fixtures")
OUT = os.path.join(HERE, "golden")

TICKS = [0, 96, 192, 384, 385, 100000]
SPEEDS = [0, 5, -5]
BEATS = [0.0, 0.5, 1.0, 2.5, 16.0]
BARS = [0, 1, 2, 3, 10]
TIMES_S = [0.0, 0.5, 1.0, 2.5, 10.0]
TIMES_MS = [0, 500, 1000, 2500, 10000]

VALID = ["fmt0_ppq96", "utf8", "fmt1_kar", "smpte", "multi_tempo", "beyond_eof"]
ALL = VALID + ["empty", "truncated"]


def fixture_path(name):
    return os.path.join(FIXDIR, name + ".mid")


def ops_for(fixture, valid):
    ops = [{"op": "read", "file": fixture_path(fixture), "seekFileChunkID": False}]
    ops.append({"op": "firstBpm", "file": fixture_path(fixture)})
    if not valid:
        return ops
    f = fixture_path(fixture)
    for tick in TICKS:
        for speed in SPEEDS:
            ops.append({"op": "timeFromTick", "file": f, "tick": tick, "bpmSpeed": speed})
            ops.append({"op": "tickFromTimeMs", "file": f, "time_ms": tick, "bpmSpeed": speed})
        ops.append({"op": "beatFromTick", "file": f, "tick": tick})
        ops.append({"op": "barFromTick", "file": f, "tick": tick})
    for t in TIMES_S:
        for speed in SPEEDS:
            ops.append({"op": "tickFromTime", "file": f, "time_s": t, "bpmSpeed": speed})
    for b in BEATS:
        ops.append({"op": "tickFromBeat", "file": f, "beat": b})
    for bar in BARS:
        ops.append({"op": "tickFromBar", "file": f, "bar": bar})
    ops.append({"op": "barCount", "file": f})
    return ops


def main():
    os.makedirs(OUT, exist_ok=True)
    total = 0
    for fixture, valid in [(n, n in VALID) for n in ALL]:
        ops = ops_for(fixture, valid)
        lines = "\n".join(json.dumps(o, separators=(",", ":")) for o in ops) + "\n"
        with subprocess.Popen([HARNESS], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              text=True) as p:
            out, _ = p.communicate(lines)
        base = os.path.join(OUT, fixture)
        with open(base + ".input.jsonl", "w") as f:
            f.write(lines)
        with open(base + ".jsonl", "w") as f:
            f.write(out)
        n = len(out.strip().splitlines())
        total += n
        print(f"{fixture}: {n} cases")
    print(f"total {total} golden cases in {OUT}")


if __name__ == "__main__":
    main()
