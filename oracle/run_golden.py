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


def ensure_built(target, source):
    """Build when missing OR older than its source (never run a stale binary)."""
    src = os.path.join(HERE, source)
    if not os.access(target, os.X_OK) or os.path.getmtime(target) < os.path.getmtime(src):
        subprocess.run(["make", "-s", os.path.basename(target)], cwd=HERE, check=True)


HARNESS = os.path.join(HERE, "midi_harness")
ensure_built(HARNESS, "midi_harness.cpp")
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


SONG_HARNESS = os.path.join(HERE, "song_harness")
ensure_built(SONG_HARNESS, "song_harness.cpp")


def run_scenario(harness, ops, name):
    """Run one scenario script through a fresh harness process (cwd=HERE so
    relative fixture paths resolve). Returns (input_lines, output_text)."""
    lines = "\n".join(json.dumps(o, separators=(",", ":")) for o in ops) + "\n"
    with subprocess.Popen([harness], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, cwd=HERE) as p:
        out, _ = p.communicate(lines)
    base = os.path.join(OUT, name)
    with open(base + ".input.jsonl", "w") as f:
        f.write(lines)
    with open(base + ".jsonl", "w") as f:
        f.write(out)
    return len(out.strip().splitlines())


def song_scenarios():
    """M2 scenarios through song_harness (Utils/SongDatabase originals)."""
    import shutil
    import tempfile

    N = "fixtures/ncn"
    K = "fixtures/kar"
    total = 0
    with tempfile.TemporaryDirectory(dir=HERE) as tmp:
        db = os.path.join(tmp, "s1.db3")
        # 1) cur/lyr/paths — no session needed
        ops = [
            {"op": "readCurFile", "file": N + "/Cursor/12345.CUR", "resolution": 96},
            {"op": "readCurFile", "file": N + "/Cursor/alt.cur", "resolution": 96},
            {"op": "readCurData", "data_b64": "CgAGAMAHAA==", "resolution": 96},
            {"op": "readLyrics", "file": N + "/Lyrics/12345.LYR"},
            {"op": "readLyrics", "file": N + "/Lyrics/short.lyr"},
            {"op": "readLyrics", "file": N + "/Lyrics/crlf.lyr"},
            {"op": "readLyrics", "file": N + "/Lyrics/mixed.lyr"},
            {"op": "readLyrics", "file": N + "/Lyrics/mixed2.lyr"},
            {"op": "getCurFilePath", "mid": N + "/Song/12345.mid"},
            {"op": "getCurFilePath", "mid": N + "/Song/alt.mid"},
            {"op": "getCurFilePath", "mid": N + "/Song/alt2.mid"},
            {"op": "getCurFilePath", "mid": N + "/Song/none.mid"},
            {"op": "getLyrFilePath", "mid": N + "/Song/12345.mid"},
            {"op": "getLyrFilePath", "mid": N + "/Song/alt.mid"},
            {"op": "getLyrFilePath", "mid": N + "/Song/alt2.mid"},
            {"op": "getLyrFilePath", "mid": N + "/Song/none.mid"},
            {"op": "isNCNPath", "dir": "fixtures/ncn"},
            {"op": "isNCNPath", "dir": "fixtures/kar"},
            {"op": "isNCNPath", "dir": "fixtures"},
        ]
        total += run_scenario(SONG_HARNESS, ops, "song_cur_lyr")
        # 2) insertNCN
        ops = [
            {"op": "newSession", "id": "s1", "db": db},
            {"op": "insertNCN", "session": "s1", "ncnPath": N, "songId": "12345",
             "mid": N + "/Song/12345.mid"},
            {"op": "insertNCN", "session": "s1", "ncnPath": N, "songId": "bad",
             "mid": N + "/Song/bad.mid"},
            {"op": "insertNCN", "session": "s1", "ncnPath": N, "songId": "bad2",
             "mid": N + "/Song/bad.mid"},
            {"op": "insertNCN", "session": "s1", "ncnPath": N, "songId": "alt2",
             "mid": N + "/Song/alt2.mid"},
        ]
        total += run_scenario(SONG_HARNESS, ops, "song_ncn_insert")
        # 3) insertKAR
        ops = [
            {"op": "newSession", "id": "s2", "db": os.path.join(tmp, "s2.db3")},
            {"op": "insertKAR", "session": "s2", "karPath": K, "songId": "-------",
             "karFilePath": K + "/song name.v2.kar", "fileName": "song name.v2.kar"},
        ]
        total += run_scenario(SONG_HARNESS, ops, "song_kar_insert")
        # 4) search: seed NCN + KAR, then exercise all search types incl.
        # next/prev/nextType cycling and the KAR arm of ByAll.
        ops = [
            {"op": "newSession", "id": "s3", "db": os.path.join(tmp, "s3.db3")},
            {"op": "insertNCN", "session": "s3", "ncnPath": N, "songId": "12345",
             "mid": N + "/Song/12345.mid"},
            {"op": "insertKAR", "session": "s3", "karPath": K, "songId": "-------",
             "karFilePath": K + "/song name.v2.kar", "fileName": "song name.v2.kar"},
            {"op": "search", "session": "s3", "type": 0, "text": "เพลง"},
            {"op": "searchNext", "session": "s3"},
            {"op": "searchPrev", "session": "s3"},
            {"op": "search", "session": "s3", "type": 0, "text": "name"},
            {"op": "search", "session": "s3", "type": 1, "text": "12345"},
            {"op": "search", "session": "s3", "type": 2, "text": "ทดสอบ"},
            {"op": "search", "session": "s3", "type": 3, "text": "นักร้อง"},
            {"op": "search", "session": "s3", "type": 0, "text": "zzz"},
            {"op": "nextType", "session": "s3", "text": "12345"},
        ]
        total += run_scenario(SONG_HARNESS, ops, "song_search")
    return total


def main():
    os.makedirs(OUT, exist_ok=True)
    total = 0
    for fixture, valid in [(n, n in VALID) for n in ALL]:
        ops = ops_for(fixture, valid)
        lines = "\n".join(json.dumps(o, separators=(",", ":")) for o in ops) + "\n"
        with subprocess.Popen([HARNESS], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              text=True, cwd=HERE) as p:
            out, _ = p.communicate(lines)
        base = os.path.join(OUT, fixture)
        with open(base + ".input.jsonl", "w") as f:
            f.write(lines)
        with open(base + ".jsonl", "w") as f:
            f.write(out)
        n = len(out.strip().splitlines())
        total += n
        print(f"{fixture}: {n} cases")
    total += song_scenarios()
    print(f"total {total} golden cases in {OUT}")


if __name__ == "__main__":
    main()
