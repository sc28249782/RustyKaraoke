//! CLI: print every song row of a (RustyKaraoke or imported) database as
//! JSONL. Usage: list-songs [db]
//!
//! Output is human-facing UTF-8 JSON (not the base64 oracle form).

use rusty_core::songdb::SongDb;
use std::path::Path;

fn main() {
    let db_path = std::env::args().nth(1).unwrap_or_else(|| {
        rusty_core::config::Config::load(Path::new("rusty-karaoke.json"))
            .unwrap_or_else(|_| rusty_core::config::Config::defaults())
            .database_path
            .to_string_lossy()
            .into_owned()
    });
    let db = match SongDb::open(std::path::Path::new(&db_path)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("cannot open {}: {e}", db_path);
            std::process::exit(1);
        }
    };
    for r in db.rows() {
        let line = serde_json::json!({
            "id": r.id,
            "name": r.name,
            "artist": r.artist,
            "keyname": r.keyname,
            "tempo": r.tempo,
            "songtype": r.songtype,
            "lyrics": r.lyrics,
            "path": r.path,
        });
        println!("{}", serde_json::to_string(&line).unwrap());
    }
}
