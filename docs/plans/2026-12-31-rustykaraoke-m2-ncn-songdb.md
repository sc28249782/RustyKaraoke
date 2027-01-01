# RustyKaraoke M2 — NCN Songs + SongDatabase — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Port the NCN song format (.lyr/.cur), `insertNCN`/`insertKAR`, the song-database (schema, search, rebuild) and a one-time import of the user's existing `Database.db3` into `rusty-core`, all oracle-gated byte-for-byte against the original C++ classes.

**Architecture:** New C++ oracle harness `song_harness` (Qt5Core + Qt5Sql) over the original `Utils`, `SongDatabase`, `Song` classes; goldens via `run_golden.py`. Rust side adds `ncn` + `songdb` modules to `rusty-core` (rusqlite with bundled SQLite) and a `config` module (re-implemented, NOT oracle-gated per spec). `midi_harness`/M1 goldens stay untouched.

**Tech Stack:** existing workspace + `rusqlite` (feature `bundled`), harness links Qt5Core+Qt5Sql.

**Spec:** `docs/superpowers/specs/2026-12-31-rustykaraoke-design.md` (Scope decisions: fresh DB + one-time import; NCN parity-critical; single SF is M3; config re-implemented)

## Global Constraints

- Same as M1 (GPLv3, no closed-source deps, Qt harness-only, WSL primary + Windows `cargo check`).
- Oracle = byte-exact output lines; float behavior in ported units is int-truncation parity (`bpm()` float → int store) — pin exactly.
- The original's SQL strings are copied **verbatim** (including the ByAll UNION-ALL ordering quirk and `LIMIT` placement) — the port must produce identical rows for identical DBs.
- SQLite versions differ between the harness (system libsqlite3 via Qt) and rusqlite `bundled`; query-result parity is the gate, and Thai string ordering under BINARY collation is version-stable. If a row ever mismatches on ordering, that is a real finding — debug, never paper over.

## Review Focus

1. Odd-length `.CUR` file: the original appends one more cursor with `b2 = 0` (locals initialized per loop) — pin with fixture. Rust must not drop the trailing entry.
2. `.lyr` header handling differs by caller: `readLyrics` skips 4 lines and returns the REST (with newlines); `insertNCN` reads lines 1-3 as name/artist/key and joins lines 5-8 with spaces. Both pinned separately.
3. Path derivation tries extensions in order `.CUR`, `.cur`, `.Cur` (`.LYR`, `.lyr`, `.Lyr`) with existence checks and returns `""` on miss — including the Qt `replace(len-4, 4, …)` semantics. Pin all three variants + miss.
4. `insertNCN` gate: `bpm == 0` → no insert; `bpm` value stored is `firstBpm(mid)` **as int**. Pin a KAR fixture whose first tempo event bpm() is non-integer (tempo bytes giving e.g. 666666 → 90.0 exact; use 631579 µs → 95.0... choose tempo = 618927 µs → bpm() ≈ 96.945 → stored 96) to prove truncation.
5. Search: `ByAll` UNION-ALL runs four sub-SELECTs and takes the first row; `LIKE` binding is `s%` (×3) and `%s%` (×1, KAR names only). Pin search/next/previous over a seeded multi-type DB.

---

### Task 1: Oracle extension — `song_harness` + NCN fixtures + goldens

**Files:**
- Create: `oracle/song_harness.cpp` (links original `Utils.cpp`, `Song.cpp`, `SongDatabase.cpp`, `Midi/MidiFile.cpp`, `Midi/MidiEvent.cpp`, `Midi/MidiHelper.cpp`; `-lQt5Sql`; codec pinned `TIS-620` in `main()`)
- Create: `oracle/fixtures/ncn/` (Song/Cursor/Lyrics tree, built by `make_fixtures.py`), `oracle/fixtures/kar/`
- Modify: `oracle/make_fixtures.py`, `oracle/run_golden.py`, `oracle/Makefile` (new target)

**Interfaces:**
- Consumes: original `Utils::readCurFile(QString|QByteArray, uint32_t)`, `Utils::readLyrics(QString)`, `SongDatabase::isNCNPath/getCurFilePath/getLyrFilePath/insertNCN/insertKAR/setNcnPath/search/searchNext/searchPrevious/nextType`, `Song` accessors.
- Produces: JSONL ops (one result line each):
  - `{"op":"readCurFile","file":…,"resolution":N}` → `{"cursor":[i64…]}`; also `{"op":"readCurData","data_b64":…}` variant for in-memory path.
  - `{"op":"readLyrics","file":…}` → `{"lyrics_b64":…}`
  - `{"op":"getCurFilePath","mid":…}` / `getLyrFilePath` → `{"path":…}` (existence checks run against the fixture tree)
  - `{"op":"isNCNPath","dir":…}` → `{"ok":bool}`
  - `{"op":"insertNCN","ncnPath":…,"songId":…,"mid":…,"db":…}` → harness opens a PRIVATE temp SQLite db (copy of an empty template), runs `setNcnPath` + `insertNCN`, then dumps `SELECT * FROM songs` → `{"inserted":bool,"rows":[{col…}]}` (TIS-620 text serialized as UTF-8 base64)
  - `{"op":"insertKAR","karPath":…,"songId":…,"karFilePath":…,"fileName":…,"db":…}` → same shape
  - `{"op":"search","db":…,"type":…,"text":…}` (and `searchNext`/`searchPrev` with seeded db) → `{"row":{…}|null}`; db seeded via a `{"op":"insertNCN"…}` sequence on the same copied file
- Fixtures (all paths relative, forward slashes):
  - `ncn/Song/12345.mid` (tiny valid MIDI, bpm 120), `ncn/Cursor/12345.CUR` (byte pairs incl. one odd trailing byte), `ncn/Cursor/alt.cur`, `ncn/Cursor/alt2.Cur`, `ncn/Lyrics/12345.LYR` (TIS-620: title/artist/key line + blank + 4 lyric lines), `ncn/Lyrics/alt.lyr`
  - `ncn/Song/bad.mid` (truncated → firstBpm 0 → insertNCN false)
  - `ncn/Lyrics/short.lyr` (fewer than 4 lyric lines → pins `readLine()` on missing lines returning empty)
  - `kar/song name.v2.kar` (valid .kar with lyrics + tempo 618927 µs ≈ 96.945 bpm) — pins multi-dot name (name = "song name") and int truncation of bpm()
  - `ncn_tree_root/` for `isNCNPath` true/false cases
- [ ] **Step 1:** Extend `make_fixtures.py` to write the NCN/KAR fixtures above (Python stdlib; MIDI built like M1; `.CUR` as raw byte pairs; `.LYR` as TIS-620 bytes via the pinned mapping from M1's oracle-decoded table).
- [ ] **Step 2:** Write `oracle/song_harness.cpp` with the ops above (serialize like M1: alphabetical keys, ints as ints, base64 for text; `readLine()` on EOF returns `""` — replicate Qt).
- [ ] **Step 3:** `make -C oracle song_harness` builds; extend `run_golden.py` with the new ops×fixtures grid; regenerate → `oracle/golden/` gains the new cases (M1 goldens unchanged).
- [ ] **Step 4:** Eyeball: insertNCN of 12345 inserts a row with bpm 120, name/artist/key/lyrics TIS-decoded; bad.mid → inserted:false; search ops return expected rows. Commit.

### Task 2: Port `ncn` module (cur/lyr/paths)

**Files:**
- Create: `crates/rusty-core/src/ncn.rs`; Test: `crates/rusty-core/tests/ncn.rs` (golden compare, M1 pattern)

**Interfaces:**
- Consumes: Task 1 goldens; `decode_tis620` (M1, `pub(crate)`).
- Produces:
  - `pub fn read_cur_file(data: &[u8], resolution: u32) -> Vec<i64>` — u16 LE pairs, `cs = (b1 as i64 + ((b2 as i64) << 8)) * resolution as i64 / 24` (int truncation), trailing odd byte → one more entry with b2 = 0.
  - `pub fn read_lyrics(data: &[u8]) -> String` — TIS-620 decode, drop first 4 lines, keep the rest verbatim (decoded).
  - `pub fn get_cur_file_path(mid: &Path, root: &Path) -> Option<PathBuf>` / `get_lyr_file_path` — mirror the original's extension search order and existence checks; `None` on miss.
  - `pub fn is_ncn_path(dir: &Path) -> bool`
- [ ] **Step 1: Write the failing test** — golden compare for `readCurFile` (both fixtures incl. odd trailing byte), `readLyrics` (normal + short), `getCurFilePath`/`getLyrFilePath` (3 variants + miss), `isNCNPath` (true/false).
- [ ] **Step 2: Run → FAIL** (missing API).
- [ ] **Step 3: Implement** `ncn.rs` (line-splitting on `\n` semantics matched to golden: `QTextStream::readLine` strips the line terminator; `readAll` keeps the rest verbatim).
- [ ] **Step 4: Run → PASS.** Commit.

### Task 3: Port `songdb` module

**Files:**
- Modify: `Cargo.toml` (+`rusqlite` `bundled`); Create: `crates/rusty-core/src/songdb.rs`; Test: `crates/rusty-core/tests/songdb.rs`

**Interfaces:**
- Consumes: Task 1 goldens (`insertNCN`, `insertKAR`, `search*`); Task 2 `ncn` module; M1 `first_bpm`, `read_midi`, `MidiEvent::bpm`.
- Produces:
  - `pub struct SongRow { pub id: String, pub name: String, pub artist: String, pub keyname: String, pub tempo: i32, pub songtype: String, pub lyrics: String, pub path: String }`
  - `pub enum SearchType { ByAll, ById, ByName, ByArtist }` (original SongDatabase.h order)
  - `pub struct SongDb { /* rusqlite::Connection */ }` with:
    - `SongDb::open(path)` — create `songs` + `miscellaneous` + 4 indexes when file absent (schema SQL copied verbatim from the original's strings)
    - `SongDb::open_in_memory() -> SongDb` (test/golden driver)
    - `pub fn insert_ncn(&self, ncn_root: &Path, song_id: &str, mid: &Path) -> Result<bool>` — gate order: cur path missing → false; lyr path missing → false; `first_bpm(mid) == 0` → false; read lyr lines 1-3 = name/artist/key, skip line 4, lyrics = lines 5-8 joined `a + " " + b + " " + c + " " + d`; `path` = mid path minus `ncn_root` prefix; INSERT INTO songs VALUES (8 params) — original does NOT check exec() success: mirror (return true after exec).
    - `pub fn insert_kar(&self, kar_root: &Path, song_id: &str, kar: &Path, file_name: &str) -> Result<bool>` — bpm = first tempo event's `bpm()` **truncated to int** (120 if none); name = file_name up to first `.`; lyrics = first 4 `\n|\r\n|\r`-split pieces joined with trailing spaces like the original.
    - `pub fn search(&self, text: &str, st: SearchType) -> Option<SongRow>` / `search_next` / `search_previous` — SQL strings copied verbatim (incl. ByAll UNION-ALL + `songtype != 'KAR'` guards and `LIMIT 1` placement); `search_next/prev` reproduce the seek-index behavior; `next_type` cycles the search type exactly as the original.
    - `pub fn remove_current_song(&self, song: &SongRow) -> bool` (DELETE by id+name+songtype+path; storage deletion is M3/UI concern — out of scope here)
    - `pub fn rebuild_ncn(&self, ncn_root: &Path, kar_root: &Path) -> Result<(usize, usize)>` — the original `run()`: DELETE FROM songs; vacuum; transaction; drop indexes; iterate `*.mid`/`*.MID` recursively under `Song/` then `*.kar`/`*.KAR`/`*.mid`/`*.MID` under kar root; insert each (id = filename stem for NCN, "-------" for KAR); commit; create indexes; return (inserted_count, error_count).
- [ ] **Step 1: Write the failing test** — golden compare for insertNCN (12345 → row bpm 120; bad.mid → false), insertKAR (name truncation, bpm truncation), search/next/prev seeded ops; plus unit: rebuild over the fixture tree returns expected counts.
- [ ] **Step 2: Run → FAIL.**
- [ ] **Step 3: Implement** `songdb.rs` (rusqlite; `LIKE` binding strings exactly `s%` ×3 + `%s%`; QRegExp split = alternation `\n`, `\r\n`, `\r` in that order).
- [ ] **Step 4: Run → PASS.** Commit.

### Task 4: `config` module (re-implemented, NOT oracle-gated) + `import-db` + `list-songs` CLI

**Files:**
- Create: `crates/rusty-core/src/config.rs`, Test: `crates/rusty-core/tests/config.rs`
- Create: `crates/rusty-core/src/bin/import-db.rs`, `crates/rusty-core/src/bin/list-songs.rs`
- Modify: `crates/rusty-core/src/lib.rs`, `README.md`

**Interfaces:**
- Produces:
  - `pub struct Config { pub database_path: PathBuf, pub ncn_path: PathBuf, pub kar_path: PathBuf, /* … */ }` — `Config::load()` / `save()` persisted as human-readable TOML at `./rusty-karaoke.toml` (next to the binary/cwd — the app layout is M4's call; document the choice). Unit-tested (round-trip), no oracle.
  - `import-db <source.db3> [dest]` — copies the user's original `Database.db3` into place; verifies the `songs` table shape (`PRAGMA table_info`) and reports count; if the old pre-`miscellaneous` schema is detected, runs the `update-database.sql` equivalent (execute its statements; `vacuum`) — matching original `isNewVersion`/`updateToNewVersion` semantics, verified by a unit test against a hand-built old-schema db.
  - `list-songs [db]` — prints every `songs` row as JSONL (SongRow fields, text as UTF-8).
- [ ] **Step 1:** Write failing tests (config round-trip; import-db on an in-memory old-schema DB creates `miscellaneous` and keeps rows).
- [ ] **Step 2: Run → FAIL.** **Step 3: implement.** **Step 4: Run → PASS.**
- [ ] **Step 5:** Manual smoke on a copy of a real `Database.db3` if the user provides one (deferred to M4 otherwise). Commit.

### Task 5: M2 close-out

- [ ] **Step 1:** `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `cargo check -p rusty-core --target x86_64-pc-windows-gnu`, `oracle/diff_dump.sh` (M1 regression) — all green.
- [ ] **Step 2:** README update (NCN usage lines). Commit.

## Notes for executors

- `QRegExp("\n|\r\n|\r")` alternation is ordered — `\n` wins over `\r\n`; replicate with a hand-rolled splitter (a regex crate is not justified).
- `readLine()` on a stream at EOF returns `""` (Qt semantics) — `insertNCN` on a short .lyr must produce empty-joined fields, not an error, as long as the file opened.
- `bpm()` on a tempo event with malformed data reads past the buffer in C++ — the M1 port reads zero-padded; keep that here (same ruling).
- The ByAll `LIMIT 1` sits on the OUTER select while each UNION arm has its own inner `ORDER BY … LIMIT 1` — copy the SQL strings verbatim, do not "fix" them.
- KAR insert stores artist/keyname as `""` and id `"-------"` (set by the rebuild caller, not insertKAR itself — match the call sites).
