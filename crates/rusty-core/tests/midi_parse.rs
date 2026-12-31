//! M1 Task 5: byte-exact golden compare of the Rust MidiFile port against the
//! original C++ classes (oracle golden files).

#[path = "golden_runner.rs"]
mod golden_runner;

use golden_runner::{build_read_output, fixtures_dir, for_each_case, read_fail_output};
use rusty_core::{first_bpm, read_midi};
use std::path::Path;

#[test]
fn canon_equality_read_ops_match_oracle() {
    let mut checked = 0;
    for_each_case(|fixture, op, golden_line| {
        if op["op"].as_str() != Some("read") {
            return;
        }
        checked += 1;
        let file = op["file"].as_str().unwrap();
        let seek = op["seekFileChunkID"].as_bool().unwrap_or(false);
        let result = read_midi(Path::new(file), seek);
        let actual = match result {
            Ok(mf) => build_read_output(
                true,
                mf.format_type(),
                mf.number_of_tracks(),
                mf.resolution(),
                mf.division_type() as i32,
                &mf.lyrics(),
                mf.lyrics_cursor(),
                [
                    mf.events().len(),
                    mf.tempo_events().len(),
                    mf.lyrics_events().len(),
                    mf.controller_events().len(),
                    mf.program_change_events().len(),
                    mf.time_signature_events().len(),
                ],
                &golden_runner::events_to_json(mf.events()),
            ),
            Err(_) => read_fail_output(),
        };
        assert_eq!(
            serde_json::to_string(&actual).unwrap(),
            golden_line,
            "fixture {fixture} read mismatch"
        );
    });
    assert!(checked >= 5, "expected at least the 7 read ops, got {checked}");
}

#[test]
fn first_bpm_matches_oracle() {
    let mut checked = 0;
    for_each_case(|_fixture, op, golden_line| {
        if op["op"].as_str() != Some("firstBpm") {
            return;
        }
        checked += 1;
        let file = op["file"].as_str().unwrap();
        let bpm = first_bpm(Path::new(file));
        let actual = serde_json::json!({ "bpm": bpm });
        assert_eq!(
            serde_json::to_string(&actual).unwrap(),
            golden_line,
            "firstBpm mismatch for {file}"
        );
    });
    assert!(checked >= 5, "expected 7 firstBpm ops, got {checked}");
}

#[test]
fn malformed_file_returns_false() {
    let empty = fixtures_dir().join("empty.mid");
    let truncated = fixtures_dir().join("truncated.mid");
    assert!(read_midi(&empty, false).is_err());
    assert!(read_midi(&truncated, false).is_err());
}
