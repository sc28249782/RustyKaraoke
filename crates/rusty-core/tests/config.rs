//! M2 Task 4: config (re-implemented, NOT oracle-gated) + import/migration.

use rusty_core::config::Config;
use rusty_core::import;
use std::path::Path;

#[test]
fn config_round_trip() {
    let p = std::env::temp_dir().join("rk_config_test.toml");
    let c = Config {
        database_path: Path::new("/tmp/some/Data.db3").into(),
        ncn_path: Path::new("Songs/NCN").into(),
        kar_path: Path::new("Songs/KAR").into(),
        soundfont_path: Path::new("").into(),
    };
    c.save(&p).expect("save");
    let loaded = Config::load(&p).expect("load");
    assert_eq!(c, loaded);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn config_missing_file_gives_defaults() {
    let p = std::env::temp_dir().join("rk_config_missing.toml");
    let _ = std::fs::remove_file(&p);
    let c = Config::load(&p).expect("defaults on missing file");
    assert_eq!(c, Config::defaults());
}

#[test]
fn import_migrates_old_schema() {
    let dir = std::env::temp_dir().join("rk_import_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("old.db3");
    let conn = rusqlite::Connection::open(&src).unwrap();
    // OLD schema: songs WITHOUT the miscellaneous table, with old-style index.
    conn.execute(
        "CREATE TABLE songs (id TEXT COLLATE NOCASE, name TEXT COLLATE NOCASE, \
         artist TEXT COLLATE NOCASE, keyname TEXT, tempo INTEGER, songtype TEXT, \
         lyrics TEXT, path TEXT)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO songs VALUES ('1','old song','artist','C',120,'NCN','lyr','/Song/1.mid')",
        [],
    )
    .unwrap();
    conn.execute("CREATE INDEX id_idx ON songs(id)", []).unwrap();
    drop(conn);

    let dest = dir.join("new.db3");
    let count = import::import_database(&src, &dest).expect("import");
    assert_eq!(count, 1);

    let conn = rusqlite::Connection::open(&dest).unwrap();
    // miscellaneous table now exists (new-version marker).
    let misc: i64 = conn
        .query_row(
            "SELECT Count(*) FROM sqlite_master WHERE type='table' AND name='miscellaneous'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(misc, 1);
    let rows: i64 = conn.query_row("SELECT Count(*) FROM songs", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 1);
    let name: String = conn
        .query_row("SELECT name FROM songs WHERE id='1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "old song");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_rejects_wrong_shape() {
    let dir = std::env::temp_dir().join("rk_import_bad");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("bad.db3");
    let conn = rusqlite::Connection::open(&src).unwrap();
    conn.execute("CREATE TABLE songs (a TEXT, b TEXT)", []).unwrap();
    drop(conn);
    let dest = dir.join("out.db3");
    assert!(import::import_database(&src, &dest).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
