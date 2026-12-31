//! One-time import of a user's existing HandyKaraoke `Database.db3`
//! (spec: fresh DB + one-time import; schema-compatible, not byte-faithful).
//!
//! Steps mirror the original's semantics: verify the `songs` table shape,
//! detect the old pre-`miscellaneous` schema and run the original's
//! `update-database.sql` statement-for-statement (embedded, GPLv3), then
//! create the search indexes and report the row count.

use std::path::Path;

use rusqlite::Connection;

/// Verbatim copy of the original's qrc update-database.sql (GPLv3, from the
/// HandyKaraoke repo). Executed statement-by-statement on ';' like
/// SongDatabase::updateToNewVersion does.
const UPDATE_DATABASE_SQL: &str = include_str!("../assets/update-database.sql");

const EXPECTED_SONGS_COLUMNS: [&str; 8] =
    ["id", "name", "artist", "keyname", "tempo", "songtype", "lyrics", "path"];

/// Copy `source` db3 to `dest`, verify shape, migrate old schema, create
/// indexes. Returns the number of songs. Fails loudly on shape mismatch —
/// never mutates the source.
pub fn import_database(source: &Path, dest: &Path) -> Result<usize, String> {
    std::fs::copy(source, dest)
        .map_err(|e| format!("copy {} -> {}: {e}", source.display(), dest.display()))?;

    let conn = Connection::open(dest).map_err(|e| e.to_string())?;

    // Verify songs shape (order + names) via PRAGMA table_info.
    let mut stmt = conn
        .prepare("PRAGMA table_info(songs)")
        .map_err(|e| e.to_string())?;
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    drop(stmt);
    if cols != EXPECTED_SONGS_COLUMNS {
        return Err(format!(
            "unexpected `songs` schema in {}: found columns {cols:?}, expected {EXPECTED_SONGS_COLUMNS:?}",
            source.display()
        ));
    }

    // Old-version marker: the original's isNewVersion() = "miscellaneous exists".
    let has_misc: bool = conn
        .query_row(
            "SELECT Count(*) FROM sqlite_master WHERE type='table' AND name='miscellaneous'",
            [],
            |r| r.get::<_, i64>(0).map(|c| c > 0),
        )
        .map_err(|e| e.to_string())?;
    if !has_misc {
        // updateToNewVersion: split on ';', execute each, then vacuum.
        for sql in UPDATE_DATABASE_SQL.split(';') {
            if sql.trim().is_empty() {
                continue;
            }
            let _ = conn.execute_batch(sql); // original ignores exec() failures
        }
        let _ = conn.execute_batch("vacuum");
    }

    // Search indexes (original: createIndex after every rebuild; only missing
    // ones are created here — IF NOT EXISTS is our own import-time kindness).
    for sql in [
        "CREATE INDEX IF NOT EXISTS id_idx ON songs(id)",
        "CREATE INDEX IF NOT EXISTS name_idx ON songs(name)",
        "CREATE INDEX IF NOT EXISTS artist_idx ON songs(artist)",
        "CREATE INDEX IF NOT EXISTS compound_idx ON songs(id,name,artist)",
    ] {
        let _ = conn.execute(sql, []);
    }

    let count: i64 = conn
        .query_row("SELECT Count(*) FROM songs", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(count as usize)
}
