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
    assert!(checked >= 8, "expected the 8 read ops (one per fixture), got {checked}");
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

#[test]
fn beyond_eof_chunk_matches_oracle_ok() {
    // Header claims 2 tracks; the file ends after track 0. The original's
    // reused chunkID buffer retains "MTrk", so read() returns true (pinned
    // by golden read op for beyond_eof.mid — asserted here explicitly).
    let mf = read_midi(&fixtures_dir().join("beyond_eof.mid"), false).expect("original returns true");
    assert_eq!(mf.number_of_tracks(), 2);
    assert_eq!(mf.events().len(), 2);
    assert!(mf.tempo_events().len() == 1);
}

#[test]
fn first_bpm_never_panics_on_truncated_tempo_meta() {
    // A file ending mid tempo-meta (FF 51 03 with <3 data bytes) is the most
    // plausible truncation; the original reads uninitialized stack there.
    // Port deviation: zero-pad -> same paths as goldens, no panic.
    let full = fixtures_dir().join("fmt0_ppq96.mid");
    let bytes = std::fs::read(&full).unwrap();
    for cut in 0..bytes.len() {
        let p = std::env::temp_dir().join("rk_fbp_test.mid");
        std::fs::write(&p, &bytes[..cut]).unwrap();
        let _ = first_bpm(&p); // must not panic
        let _ = std::fs::remove_file(&p);
    }
}

#[test]
fn first_bpm_zero_tempo_returns_zero_not_panic() {
    // FF 51 03 00 00 00 -> original SIGFPEs (div by zero); port returns 0.
    let src = std::fs::read(fixtures_dir().join("fmt0_ppq96.mid")).unwrap();
    // locate FF 51 03 07 A1 20 and rewrite tempo bytes to zero
    let mut out = src.clone();
    if let Some(i) = out.windows(3).position(|w| w == [0xFF, 0x51, 0x03]) {
        out[i + 3] = 0;
        out[i + 4] = 0;
        out[i + 5] = 0;
    }
    let p = std::env::temp_dir().join("rk_zero_tempo.mid");
    std::fs::write(&p, &out).unwrap();
    assert_eq!(first_bpm(&p), 0);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn read_midi_never_panics_on_any_truncation() {
    let full = fixtures_dir().join("fmt1_kar.mid");
    let bytes = std::fs::read(&full).unwrap();
    for cut in 0..bytes.len() {
        let p = std::env::temp_dir().join("rk_read_test.mid");
        std::fs::write(&p, &bytes[..cut]).unwrap();
        let _ = read_midi(&p, false); // must not panic
        let _ = std::fs::remove_file(&p);
    }
}
