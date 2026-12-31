//! M2 Task 3: songdb module — stateful golden compare (insertNCN/insertKAR/
//! search family against the original C++ harness) + rebuild unit test.

#[path = "golden_runner.rs"]
mod golden_runner;

use base64::Engine;
use golden_runner::{for_each_case, oracle_dir};
use rusty_core::ncn;
use rusty_core::songdb::{SearchType, SongDb, SongRow};
use std::collections::HashMap;
use std::path::Path;

fn b64s(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s.as_bytes())
}

fn row_json(r: &SongRow) -> serde_json::Value {
    serde_json::json!({
        "artist": b64s(&r.artist),
        "id": b64s(&r.id),
        "keyname": b64s(&r.keyname),
        "lyrics": b64s(&r.lyrics),
        "name": b64s(&r.name),
        "path": b64s(&r.path),
        "songtype": b64s(&r.songtype),
        "tempo": r.tempo,
    })
}

struct Session {
    db: SongDb,
    row: Option<SongRow>,
}

#[test]
fn songdb_ops_match_oracle() {
    let mut checked = 0;
    let mut sessions: HashMap<String, Session> = HashMap::new();
    for_each_case(|fixture, op, golden_line| {
        let kind = op["op"].as_str().unwrap_or("");
        let actual: serde_json::Value = match kind {
            "newSession" => {
                sessions.insert(
                    op["id"].as_str().unwrap().to_string(),
                    Session { db: SongDb::open_in_memory(), row: None },
                );
                serde_json::json!({ "ok": true })
            }
            "insertNCN" | "insertKAR" => {
                let s = sessions.get_mut(op["session"].as_str().unwrap()).expect("session");
                let base = oracle_dir();
                let inserted = if kind == "insertNCN" {
                    s.db.insert_ncn(
                        &base,
                        Path::new(op["ncnPath"].as_str().unwrap()),
                        op["songId"].as_str().unwrap(),
                        Path::new(op["mid"].as_str().unwrap()),
                    )
                } else {
                    s.db.insert_kar(
                        &base,
                        Path::new(op["karPath"].as_str().unwrap()),
                        op["songId"].as_str().unwrap(),
                        Path::new(op["karFilePath"].as_str().unwrap()),
                        op["fileName"].as_str().unwrap(),
                    )
                };
                let rows: Vec<serde_json::Value> = s.db.rows().iter().map(row_json).collect();
                serde_json::json!({ "inserted": inserted, "rows": rows })
            }
            "search" | "searchNext" | "searchPrev" | "nextType" => {
                let s = sessions.get_mut(op["session"].as_str().unwrap()).expect("session");
                let got = match kind {
                    "search" => {
                        s.db.set_search_type(SearchType::from_int(op["type"].as_i64().unwrap() as i32));
                        s.db.search(op["text"].as_str().unwrap())
                    }
                    "searchNext" => s.db.search_next(),
                    "searchPrev" => s.db.search_previous(),
                    "nextType" => s.db.next_type(op["text"].as_str().unwrap()),
                    _ => unreachable!(),
                };
                // SongDatabase semantics: no match leaves the previous song.
                if let Some(r) = got {
                    s.row = Some(r);
                }
                serde_json::json!({ "row": s.row.as_ref().map(row_json) })
            }
            _ => return,
        };
        checked += 1;
        assert_eq!(
            serde_json::to_string(&actual).unwrap(),
            golden_line,
            "fixture {fixture} op {kind} mismatch"
        );
    });
    assert!(checked >= 18, "expected all 18 songdb golden ops, got {checked}");
}

#[test]
fn open_creates_parent_dirs_and_never_panics() {
    let dir = std::env::temp_dir().join("rk_open_test/sub/deeper");
    let _ = std::fs::remove_dir_all(&dir);
    let db_path = dir.join("Data.db3");
    let db = SongDb::open(&db_path).expect("creates parents like the original mkpath");
    db.insert_ncn(
        &oracle_dir(),
        Path::new("fixtures/ncn"),
        "12345",
        Path::new("fixtures/ncn/Song/12345.mid"),
    );
    assert_eq!(db.rows().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_returns_err_when_parent_is_a_file() {
    let dir = std::env::temp_dir().join("rk_open_bad");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("afile"), b"x").unwrap();
    // path whose parent is a FILE -> cannot create -> Err, not panic
    assert!(SongDb::open(&dir.join("afile").join("db.db3")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rows_with_wrong_column_types_use_qt_defaults() {
    let db = SongDb::open_in_memory();
    db.conn_exec("INSERT INTO songs VALUES (NULL, 'n', 'a', 'k', 'abc', 'NCN', 'l', 'p')");
    let rows = db.rows();
    assert_eq!(rows.len(), 1, "row must not be silently dropped");
    assert_eq!(rows[0].id, "", "NULL id -> '' like QSqlQuery::toString()");
    assert_eq!(rows[0].tempo, 0, "TEXT tempo -> 0 like QSqlQuery::toInt()");
}

#[test]
fn rebuild_ncn_over_fixtures() {
    let db = SongDb::open_in_memory();
    let (processed, errors) =
        db.rebuild_ncn(&oracle_dir(), Path::new("fixtures/ncn"), Path::new("fixtures/kar"));
    assert_eq!(processed, 5, "4 mid files under Song/ + 1 kar");
    assert_eq!(errors, 2, "bad.mid (bpm 0) and alt2.mid (no .lyr) fail");
    let rows = db.rows();
    assert_eq!(rows.len(), 3, "12345 + alt + kar song inserted");
    assert!(rows.iter().any(|r| r.id == "12345" && r.tempo == 120 && r.songtype == "NCN"));
    assert!(rows.iter().any(|r| r.id == "-------" && r.songtype == "KAR" && r.name == "song name" && r.tempo == 96));
}
