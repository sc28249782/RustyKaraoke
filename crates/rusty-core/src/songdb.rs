//! Port of SongDatabase (SongDatabase.cpp) — schema, insertNCN/insertKAR,
//! the four search types (SQL strings copied VERBATIM, quirks included),
//! removeCurrentSong and the full NCN/KAR rebuild. Oracle-gated via the
//! song_harness goldens (song_ncn_insert / song_kar_insert / song_search).

use std::path::Path;

use rusqlite::Connection;

use crate::ncn;
use crate::parser::{decode_tis620, first_bpm, read_midi};

/// Original SongDatabase.h enum order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchType {
    ByAll,
    ById,
    ByName,
    ByArtist,
}

impl SearchType {
    pub fn from_int(v: i32) -> SearchType {
        match v {
            1 => SearchType::ById,
            2 => SearchType::ByName,
            3 => SearchType::ByArtist,
            _ => SearchType::ByAll,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SongRow {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub keyname: String,
    pub tempo: i32,
    pub songtype: String,
    pub lyrics: String,
    pub path: String,
}

const SCHEMA_SONGS: &str = "CREATE TABLE songs (\
                            id       TEXT    COLLATE NOCASE,\
                            name     TEXT    COLLATE NOCASE,\
                            artist   TEXT    COLLATE NOCASE,\
                            keyname  TEXT,\
                            tempo    INTEGER,\
                            songtype TEXT,\
                            lyrics   TEXT,\
                            path     TEXT\
                            )";
const SCHEMA_MISC: &str = "CREATE TABLE IF NOT EXISTS miscellaneous (\
                            name TEXT,\
                            value_str TEXT,\
                            value_num INTEGER\
                            )";

const INSERT_SQL: &str = "INSERT INTO songs VALUES (?, ?, ?, ?, ?, ?, ?, ?);";

// Search SQL — copied verbatim from SongDatabase.cpp, quirks included
// (ByAll UNION-ALL arm order, `songtype != 'KAR'` guards, LIMIT placement).
const SEARCH_BY_ALL: &str = "SELECT * FROM (SELECT * FROM songs WHERE id LIKE ? AND songtype != 'KAR' ORDER BY id LIMIT 1) \
                             UNION ALL \
                             SELECT * FROM (SELECT * FROM songs WHERE name LIKE ? AND songtype != 'KAR' ORDER BY name LIMIT 1) \
                             UNION ALL \
                             SELECT * FROM (SELECT * FROM songs WHERE artist LIKE ? AND songtype != 'KAR' ORDER BY artist LIMIT 1) \
                             UNION ALL \
                             SELECT * FROM (SELECT * FROM songs WHERE name LIKE ? AND songtype = 'KAR' ORDER BY name LIMIT 1) \
                             LIMIT 1";
const SEARCH_BY_ID: &str =
    "SELECT * FROM songs WHERE id LIKE ? ORDER BY id, name, artist LIMIT 1";
const SEARCH_BY_NAME: &str =
    "SELECT * FROM songs WHERE name LIKE ? ORDER BY name, artist, id LIMIT 1";
const SEARCH_BY_ARTIST: &str =
    "SELECT * FROM songs WHERE artist LIKE ? ORDER BY artist, name, id LIMIT 1";

const SEARCHNEXT_BY_ALL: &str = "SELECT * FROM (SELECT * FROM songs WHERE id LIKE ? AND songtype != 'KAR' ORDER BY id, name, artist) \
                                 UNION ALL \
                                 SELECT * FROM (SELECT * FROM songs WHERE name LIKE ? AND songtype != 'KAR' ORDER BY name, artist, id) \
                                 UNION ALL \
                                 SELECT * FROM (SELECT * FROM songs WHERE artist LIKE ? AND songtype != 'KAR' ORDER BY artist, name, id) \
                                 UNION ALL \
                                 SELECT * FROM (SELECT * FROM songs WHERE name LIKE ? AND songtype = 'KAR' ORDER BY name, artist, id)";
const SEARCHNEXT_BY_ID: &str = "SELECT * FROM songs WHERE id LIKE ? ORDER BY id, name, artist";
const SEARCHNEXT_BY_NAME: &str = "SELECT * FROM songs WHERE name LIKE ? ORDER BY name, artist, id";
const SEARCHNEXT_BY_ARTIST: &str =
    "SELECT * FROM songs WHERE artist LIKE ? ORDER BY artist, name, id";

pub struct SongDb {
    conn: Connection,
    search_type: SearchType,
    search_text: String,
    current_index: i64,
}

/// QSqlQuery semantics: a NULL/wrong-typed column becomes ""/0 — never drops
/// the row (the original's toString()/toInt() can't fail).
fn read_song_row(r: &rusqlite::Row) -> rusqlite::Result<SongRow> {
    let text = |i: usize| -> String { r.get::<_, Option<String>>(i).ok().flatten().unwrap_or_default() };
    Ok(SongRow {
        id: text(0),
        name: text(1),
        artist: text(2),
        keyname: text(3),
        tempo: r.get::<_, Option<i32>>(4).ok().flatten().unwrap_or(0),
        songtype: text(5),
        lyrics: text(6),
        path: text(7),
    })
}

fn bind_search(conn: &Connection, sql: &str, st: SearchType, text: &str) -> Vec<SongRow> {
    let mut stmt = match conn.prepare(sql) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let like_prefix = format!("{}%", text);
    let like_contains = format!("%{}%", text);
    let rows = match st {
        SearchType::ByAll => stmt.query_map(
            rusqlite::params![like_prefix, like_prefix, like_prefix, like_contains],
            read_song_row,
        ),
        _ => stmt.query_map(rusqlite::params![like_prefix], read_song_row),
    };
    match rows {
        Ok(it) => it.filter_map(|r| r.ok()).collect(),
        Err(_) => Vec::new(),
    }
}

/// QString::section(".", 0, 0): text before the first dot.
fn before_first_dot(s: &str) -> String {
    match s.find('.') {
        Some(i) => s[..i].to_string(),
        None => s.to_string(),
    }
}

/// QRegExp("\\n|\\r\\n|\\r") split, KeepEmptyParts — alternation is ordered:
/// \n wins over \r\n.
fn split_qregexp_lines(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            parts.push(std::mem::take(&mut cur));
        } else if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    parts.push(cur);
    parts
}

/// One QTextStream::readLine() over TIS-620-decoded text (terminator consumed).
fn read_line_at(lines: &[String], i: usize) -> String {
    lines.get(i).cloned().unwrap_or_default()
}

impl SongDb {
    /// Original constructor's fresh-database branch (schema + indexes).
    fn create_schema(conn: &Connection) {
        let _ = conn.execute(SCHEMA_SONGS, []);
        let _ = conn.execute(SCHEMA_MISC, []);
        for sql in [
            "CREATE INDEX id_idx ON songs(id); ",
            "CREATE INDEX name_idx ON songs(name); ",
            "CREATE INDEX artist_idx ON songs(artist); ",
            "CREATE INDEX compound_idx ON songs(id,name,artist); ",
        ] {
            let _ = conn.execute(sql, []);
        }
    }

    fn create_index(&self) {
        for sql in [
            "CREATE INDEX id_idx ON songs(id); ",
            "CREATE INDEX name_idx ON songs(name); ",
            "CREATE INDEX artist_idx ON songs(artist); ",
            "CREATE INDEX compound_idx ON songs(id,name,artist); ",
        ] {
            let _ = self.conn.execute(sql, []);
        }
    }

    fn drop_index(&self) {
        for sql in [
            "DROP INDEX id_idx; ",
            "DROP INDEX name_idx; ",
            "DROP INDEX artist_idx; ",
            "DROP INDEX compound_idx; ",
        ] {
            let _ = self.conn.execute(sql, []);
        }
    }

    /// In-memory db with schema (test/golden driver; mirrors a fresh file db).
    pub fn open_in_memory() -> SongDb {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        Self::create_schema(&conn);
        SongDb {
            conn,
            search_type: SearchType::ByAll,
            search_text: String::new(),
            current_index: -1,
        }
    }

    /// Original constructor: schema is created only when the file is absent;
    /// the original also `mkpath`s the database directory first. Never panics:
    /// returns Err when the file cannot be opened (e.g. parent is a file).
    pub fn open(path: &Path) -> Result<SongDb, String> {
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("mkpath {}: {e}", parent.display()))?;
            }
        }
        let fresh = !path.exists();
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        if fresh {
            Self::create_schema(&conn);
        }
        Ok(SongDb {
            conn,
            search_type: SearchType::ByAll,
            search_text: String::new(),
            current_index: -1,
        })
    }

    /// Test helper: raw SQL against the songs db (single-statement).
    pub fn conn_exec(&self, sql: &str) {
        let _ = self.conn.execute(sql, []);
    }

    /// Dump all rows (harness `SELECT *` order = rowid order).
    pub fn rows(&self) -> Vec<SongRow> {
        let mut stmt = match self
            .conn
            .prepare("SELECT id,name,artist,keyname,tempo,songtype,lyrics,path FROM songs")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map([], read_song_row) {
            Ok(it) => it.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        };
        rows
    }

    /// SongDatabase::insertNCN — gate order and text assembly pinned by golden.
    pub fn insert_ncn(&self, base: &Path, ncn_root: &Path, song_id: &str, mid: &Path) -> bool {
        let mid_str = ncn::as_qpath(mid);
        if ncn::get_cur_file_path(mid, base).is_none() {
            return false;
        }
        let lyr_path = match ncn::get_lyr_file_path(mid, base) {
            Some(p) => p,
            None => return false,
        };

        let bpm = first_bpm(&base.join(&mid_str));
        if bpm == 0 {
            return false;
        }

        let lyr_bytes = match std::fs::read(base.join(&lyr_path)) {
            Ok(b) => b,
            Err(_) => return false,
        };
        // QTextStream::readLine semantics (NOT the QRegExp split used for KAR
        // lyrics): \n-only terminators, \r before \n stripped, lone \r kept.
        let lines: Vec<String> = ncn::qt_read_lines(&decode_tis620(&lyr_bytes));
        // readLine() at EOF returns "" — missing lines become empty.
        let name = read_line_at(&lines, 0);
        let artist = read_line_at(&lines, 1);
        let key = read_line_at(&lines, 2);
        let _ = read_line_at(&lines, 3); // skipped line 4
        let lyr = format!(
            "{} {} {} {}",
            read_line_at(&lines, 4),
            read_line_at(&lines, 5),
            read_line_at(&lines, 6),
            read_line_at(&lines, 7)
        );

        let ncn_root_str = ncn::as_qpath(ncn_root);
        let path = mid_str.replace(&ncn_root_str, "");

        let _ = self.conn.execute(
            INSERT_SQL,
            rusqlite::params![song_id, name, artist, key, bpm, "NCN", lyr, path],
        );
        true
    }

    /// SongDatabase::insertKAR — bpm() truncated to int; name up to first dot.
    pub fn insert_kar(
        &self,
        base: &Path,
        kar_root: &Path,
        song_id: &str,
        kar: &Path,
        file_name: &str,
    ) -> bool {
        let kar_str = ncn::as_qpath(kar);
        let mf = match read_midi(&base.join(&kar_str), false) {
            Ok(m) => m,
            Err(_) => return false,
        };
        let bpm = match mf.tempo_events().first() {
            Some(e) => e.bpm() as i32,
            None => 120,
        };
        let name = before_first_dot(file_name);

        let pieces = split_qregexp_lines(mf.lyrics());
        let mut lyr = String::new();
        if !pieces.is_empty() {
            lyr += &pieces[0];
            lyr += " ";
        }
        if pieces.len() > 1 {
            lyr += &pieces[1];
            lyr += " ";
        }
        if pieces.len() > 2 {
            lyr += &pieces[2];
            lyr += " ";
        }
        if pieces.len() > 3 {
            lyr += &pieces[3];
        }

        let kar_root_str = ncn::as_qpath(kar_root);
        let path = kar_str.replace(&kar_root_str, "");

        let _ = self.conn.execute(
            INSERT_SQL,
            rusqlite::params![song_id, name, "", "", bpm, "KAR", lyr, path],
        );
        true
    }

    pub fn set_search_type(&mut self, t: SearchType) {
        self.search_type = t;
    }

    /// SongDatabase::search — stores text, resets result index, updates the
    /// current song ONLY when a row matches (state semantics pinned by golden).
    pub fn search(&mut self, text: &str) -> Option<SongRow> {
        self.search_text = text.to_string();
        self.current_index = 0;
        let sql = match self.search_type {
            SearchType::ByAll => SEARCH_BY_ALL,
            SearchType::ById => SEARCH_BY_ID,
            SearchType::ByName => SEARCH_BY_NAME,
            SearchType::ByArtist => SEARCH_BY_ARTIST,
        };
        let rows = bind_search(&self.conn, sql, self.search_type, text);
        rows.into_iter().next()
    }

    fn list_rows(&self, text: &str) -> Vec<SongRow> {
        let sql = match self.search_type {
            SearchType::ByAll => SEARCHNEXT_BY_ALL,
            SearchType::ById => SEARCHNEXT_BY_ID,
            SearchType::ByName => SEARCHNEXT_BY_NAME,
            SearchType::ByArtist => SEARCHNEXT_BY_ARTIST,
        };
        bind_search(&self.conn, sql, self.search_type, text)
    }

    /// SongDatabase::searchNext — seek(currentResultIndex + 1); no row → state unchanged.
    pub fn search_next(&mut self) -> Option<SongRow> {
        let idx = self.current_index + 1;
        if idx < 0 {
            return None;
        }
        let rows = self.list_rows(&self.search_text);
        match rows.get(idx as usize) {
            Some(r) => {
                self.current_index = idx;
                Some(r.clone())
            }
            None => None,
        }
    }

    /// SongDatabase::searchPrevious — seek(currentResultIndex - 1).
    pub fn search_previous(&mut self) -> Option<SongRow> {
        let idx = self.current_index - 1;
        if idx < 0 {
            return None;
        }
        let rows = self.list_rows(&self.search_text);
        match rows.get(idx as usize) {
            Some(r) => {
                self.current_index = idx;
                Some(r.clone())
            }
            None => None,
        }
    }

    /// SongDatabase::nextType — cycles the type; the ByAll arm searches the
    /// PARAMETER text, the others search the STORED text (verbatim semantics).
    pub fn next_type(&mut self, text: &str) -> Option<SongRow> {
        match self.search_type {
            SearchType::ByAll => {
                self.search_type = SearchType::ById;
                self.search(text)
            }
            SearchType::ById => {
                self.search_type = SearchType::ByName;
                let stored = self.search_text.clone();
                self.search(&stored)
            }
            SearchType::ByName => {
                self.search_type = SearchType::ByArtist;
                let stored = self.search_text.clone();
                self.search(&stored)
            }
            SearchType::ByArtist => {
                self.search_type = SearchType::ByAll;
                let stored = self.search_text.clone();
                self.search(&stored)
            }
        }
    }

    /// SongDatabase::removeCurrentSong (DB part only; storage deletion is M3/UI).
    pub fn remove_current_song(&mut self, song: &SongRow) -> bool {
        match self.conn.execute(
            "DELETE FROM songs WHERE id = ? AND name = ? AND songtype = ? AND path = ?",
            rusqlite::params![song.id, song.name, song.songtype, song.path],
        ) {
            Ok(_) => {
                self.current_index -= 1;
                true
            }
            Err(_) => false,
        }
    }

    /// SongDatabase::run() — full rebuild over the NCN Song tree and the KAR
    /// tree. Iteration order is sorted by path (the original's QDirIterator
    /// order is unspecified; goldens pin counts, not order). Returns
    /// (processed, errors) like the original's counters.
    pub fn rebuild_ncn(&self, base: &Path, ncn_root: &Path, kar_root: &Path) -> (usize, usize) {
        if !ncn::is_ncn_path(&base.join(ncn_root)) {
            return (0, 0);
        }

        let song_dir = base.join(ncn_root).join("Song");
        let mut ncn_files = collect_files(&song_dir, &["mid", "MID"]);
        let kar_dir = base.join(kar_root);
        let mut kar_files = collect_files(&kar_dir, &["kar", "KAR", "mid", "MID"]);
        ncn_files.sort();
        kar_files.sort();

        let _ = self.conn.execute("DELETE FROM songs", []);
        let _ = self.conn.execute("VACUUM", []);
        let _ = self.conn.execute_batch("BEGIN");
        self.drop_index();

        let mut processed = 0;
        let mut errors = 0;
        for f in &ncn_files {
            processed += 1;
            let id = before_first_dot(
                f.file_name().map(|s| s.to_string_lossy().into_owned()).as_deref().unwrap_or(""),
            );
            let rel = relative_to(base, f);
            if !self.insert_ncn(base, ncn_root, &id, Path::new(&rel)) {
                errors += 1;
            }
        }
        for f in &kar_files {
            processed += 1;
            let name = f.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let rel = relative_to(base, f);
            if !self.insert_kar(base, kar_root, "-------", Path::new(&rel), &name) {
                errors += 1;
            }
        }

        let _ = self.conn.execute_batch("COMMIT");
        self.create_index();
        (processed, errors)
    }
}

/// QDirIterator-style recursive walk with exact-case name filters
/// ("*.mid" matches the FILE NAME suffix, so a bare ".mid" file counts too).
fn collect_files(dir: &Path, exts: &[&str]) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let entries = match std::fs::read_dir(&d) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                if exts.iter().any(|x| name.ends_with(&format!(".{x}"))) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Path of `p` relative to `base` as a Qt-form string (forward slashes),
/// WITHOUT a leading slash (the leading "/" in stored paths comes only from
/// insertNCN/KAR's `path.replace(ncnPath, "")` semantics).
fn relative_to(base: &Path, p: &Path) -> String {
    match p.strip_prefix(base) {
        Ok(rel) => ncn::as_qpath(rel),
        Err(_) => ncn::as_qpath(p),
    }
}
