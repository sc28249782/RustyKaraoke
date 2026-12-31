//! Shared oracle-golden helpers for M1 integration tests.
#![allow(dead_code)]
//! Included by tests via `#[path = "golden_runner.rs"] mod golden_runner;`.

use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn oracle_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle")
}

pub fn fixtures_dir() -> PathBuf {
    oracle_dir().join("fixtures")
}

/// Iterate every golden case: calls f(fixture_name, input_op_json, output_line).
pub fn for_each_case(mut f: impl FnMut(&str, &Value, &str)) {
    let dir = oracle_dir().join("golden");
    let mut inputs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("golden dir exists")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jsonl") && !p.to_string_lossy().ends_with(".input.jsonl"))
        .collect();
    inputs.sort();
    for out_path in inputs {
        let stem = out_path.file_stem().unwrap().to_str().unwrap().to_string();
        let in_path = out_path.with_file_name(format!("{stem}.input.jsonl"));
        let out_lines = std::fs::read_to_string(&out_path).unwrap();
        let in_lines = std::fs::read_to_string(&in_path).unwrap();
        let outs: Vec<&str> = out_lines.lines().collect();
        let ins: Vec<&str> = in_lines.lines().collect();
        assert_eq!(ins.len(), outs.len(), "golden line count mismatch for {stem}");
        for (i, (inp, outp)) in ins.iter().zip(outs.iter()).enumerate() {
            let op: Value = serde_json::from_str(inp).expect("input op is JSON");
            let _ = i;
            f(&stem, &op, outp);
        }
    }
}

/// Build the exact `read`-op output JSON (Qt/QJsonDocument-compatible):
/// alphabetical key order (serde_json BTreeMap), no spaces, ints as ints.
pub fn build_read_output(
    ok: bool,
    format: i32,
    tracks: i32,
    resolution: i32,
    division: i32,
    lyrics: &str,
    cursor: &[i64],
    counts: [usize; 6], // all, tempo, lyrics, controller, program, timesig
    events: &[Value],
) -> Value {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let events_json = serde_json::to_string(events).unwrap();
    serde_json::json!({
        "counts": {
            "all": counts[0],
            "controller": counts[3],
            "lyrics": counts[2],
            "program": counts[4],
            "tempo": counts[1],
            "timesig": counts[5],
        },
        "cursor": cursor,
        "division": division,
        "events_b64": engine.encode(events_json.as_bytes()),
        "format": format,
        "lyrics_b64": engine.encode(lyrics.as_bytes()),
        "ok": ok,
        "resolution": resolution,
        "tracks": tracks,
    })
}

/// Serialize the event vector with the exact keys/shapes the C++ harness emits.
pub fn events_to_json(events: &[rusty_core::MidiEvent]) -> Vec<Value> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    events
        .iter()
        .map(|e| {
            serde_json::json!({
                "channel": e.channel,
                "d1": e.data1,
                "d2": e.data2,
                "data_b64": engine.encode(&e.data),
                "delta": e.delta,
                "meta": e.meta_type as u8,
                "tick": e.tick,
                "track": e.track,
                "type": e.event_type as u8,
            })
        })
        .collect()
}

pub fn read_fail_output() -> Value {
    serde_json::json!({ "ok": false })
}
