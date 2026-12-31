//! M2 Task 2: NCN module — golden compare against the original Utils/SongDatabase.

#[path = "golden_runner.rs"]
mod golden_runner;

use golden_runner::{for_each_case, oracle_dir};
use rusty_core::ncn;
use std::path::Path;

#[test]
fn ncn_ops_match_oracle() {
    let mut checked = 0;
    for_each_case(|fixture, op, golden_line| {
        let kind = op["op"].as_str().unwrap_or("");
        let actual = match kind {
            "readCurFile" | "readCurData" => {
                let res = op["resolution"].as_i64().unwrap() as u32;
                let data: Vec<u8> = if kind == "readCurFile" {
                    let f = oracle_dir().join(op["file"].as_str().unwrap());
                    std::fs::read(f).unwrap_or_default()
                } else {
                    use base64::Engine;
                    base64::engine::general_purpose::STANDARD
                        .decode(op["data_b64"].as_str().unwrap())
                        .unwrap()
                };
                serde_json::json!({ "cursor": ncn::read_cur_file(&data, res) })
            }
            "readLyrics" => {
                let f = oracle_dir().join(op["file"].as_str().unwrap());
                let data = std::fs::read(f).unwrap_or_default();
                use base64::Engine;
                serde_json::json!({
                    "lyrics_b64": base64::engine::general_purpose::STANDARD
                        .encode(ncn::read_lyrics(&data).as_bytes())
                })
            }
            "getCurFilePath" => serde_json::json!({
                "path": ncn::get_cur_file_path(Path::new(op["mid"].as_str().unwrap()), &oracle_dir())
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default()
            }),
            "getLyrFilePath" => serde_json::json!({
                "path": ncn::get_lyr_file_path(Path::new(op["mid"].as_str().unwrap()), &oracle_dir())
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default()
            }),
            "isNCNPath" => serde_json::json!({
                "ok": ncn::is_ncn_path(&oracle_dir().join(op["dir"].as_str().unwrap()))
            }),
            _ => return,
        };
        checked += 1;
        assert_eq!(
            serde_json::to_string(&actual).unwrap(),
            golden_line,
            "fixture {fixture} op {kind} mismatch"
        );
    });
    assert!(checked >= 18, "expected 18 song_cur_lyr cases, got {checked}");
}

#[test]
fn qt_read_lines_matches_qtextstream() {
    // lone \r is content; \r\n strips the \r; unterminated tail is a line.
    assert_eq!(
        ncn::qt_read_lines("AAA\rBBB\rCCC\nDDD\nEEE"),
        vec!["AAA\rBBB\rCCC", "DDD", "EEE"]
    );
    assert_eq!(
        ncn::qt_read_lines("a\r\nb\n"),
        vec!["a", "b", ""]
    );
}

#[test]
fn as_qpath_normalizes_backslashes() {
    assert_eq!(ncn::as_qpath("a\\Song\\1.mid"), "a/Song/1.mid");
    assert_eq!(ncn::as_qpath("already/fine"), "already/fine");
}
