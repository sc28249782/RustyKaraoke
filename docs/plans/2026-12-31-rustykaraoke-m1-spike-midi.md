# RustyKaraoke M1 — Oracle Spike + MIDI Core Port — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove the rust-anything oracle works against the original's C++ classes, and port `MidiFile`/`MidiEvent` parsing + tick/time math into `rusty-core` with every recorded case matching.

**Architecture:** Cargo workspace `rusty-karaoke` with three crates (`rusty-core`, `rusty-audio`, `rusty-ui`; only `rusty-core` is built in M1). A C++ JSONL harness compiles the original `MidiFile`/`MidiEvent` classes; recordings (or golden files, per spike outcome) in `oracle/` are the gate for the Rust port. MIDI parsing uses `midly`; TIS-620 decoding is a hand-rolled table matching Qt's `TIS-620` codec.

**Tech Stack:** Rust 2021, `midly` 0.6, `serde`/`serde_json`; C++17 + Qt5 (harness only); rust-anything CLI.

**Spec:** `docs/superpowers/specs/2026-12-31-rustykaraoke-design.md`

## Global Constraints

- GPLv3 for all RustyKaraoke code (derivative of GPLv3 HandyKaraoke).
- No closed-source runtime dependencies (no BASS). Qt is harness-only, never linked into Rust crates.
- Non-UTF-8 lyric bytes decode as Qt `TIS-620` regardless of platform; UTF-8 meta text also accepted.
- Targets: Linux/WSLg primary; Windows = `cargo check` cross-compile check in M1 (smoke test later milestone).
- Original source lives at `../handykaraoke-original` (already cloned, GPLv3).
- Every ported function's behavior is defined by `oracle/` recordings or golden files — never by intuition.

## Review Focus

1. TIS-620 lyric bytes (e.g. `0xA1` = ก) must decode to exact Thai Unicode — mojibake or replacement chars = failure. Pinned by Task 6 test `tis620_lyrics_match_oracle`.
2. MIDI running-status and long varlen values must parse identically (no dropped events). Pinned by Task 5 fixture `running_status.mid`.
3. Malformed/truncated MIDI file → `read()` returns false with no panic (original behavior). Pinned by Task 5 test `malformed_file_returns_false`.
4. SMPTE division files must map to the right fps and feed `timeFromTick`. Pinned by Task 6 test `smpte_division_time`.
5. `lyrics()` + `lyricsCursor()` semantics (one cursor entry per lyric event, cursor = event tick) must match the original exactly. Pinned by Task 5 golden compare.

---

### Task 1: Scaffold the `rusty-karaoke` workspace

**Files:**
- Create: `rusty-karaoke/Cargo.toml` (workspace, members: `crates/rusty-core`, `crates/rusty-audio`, `crates/rusty-ui`)
- Create: `crates/rusty-core/Cargo.toml` (empty lib), `crates/rusty-audio/Cargo.toml`, `crates/rusty-ui/Cargo.toml`
- Create: `LICENSE` (GPL-3.0 full text), `README.md` (one paragraph + build/run line)

**Interfaces:**
- Produces: workspace root `rusty-karaoke/`; `rusty-core` lib crate that all later tasks extend. No functions yet.

- [ ] **Step 1:** Create the three crates and workspace manifest (`cargo new --lib` each; workspace `[workspace] members` with `resolver = "2"`).
- [ ] **Step 2:** Copy GPL-3.0 text from `handykaraoke-original/gpl-3.0.txt` to `LICENSE`; write README naming the project, the GPLv3 notice, and the spec path.
- [ ] **Step 3:** Run `cargo build` in `rusty-karaoke/`. Expected: PASS (three empty libs).
- [ ] **Step 4:** `git init`, commit: `feat: scaffold rusty-karaoke workspace`.

### Task 2: Install oracle toolchain

**Files:** none (environment only)

- [ ] **Step 1:** `cargo install rust-anything` then `rust-anything doctor`. Record output in `oracle/notes.md`.
- [ ] **Step 2:** `sudo apt-get install -y cmake qtbase5-dev` (harness build deps; cargo/rustc/g++ already present).
- [ ] **Step 3:** `qmake --version && cmake --version && rust-anything doctor` all succeed. Commit `oracle/notes.md` with outcomes (record/harness verdict lands in Task 4).

### Task 3: C++ JSONL harness for MidiFile

**Files:**
- Create: `oracle/midi_harness.cpp` (C++17; includes `handykaraoke-original/Midi/MidiFile.{h,cpp}`, `MidiEvent.{h,cpp}` via include paths)
- Create: `oracle/fixtures/` (MIDI fixtures, generated)
- Create: `oracle/Makefile` (compile line below)

**Interfaces:**
- Consumes: original `MidiFile::read(QString, bool)`, `formatType()`, `numberOfTracks()`, `resorution()`, `divisionType()`, `lyrics()`, `lyricsCursor()`, `events()/tempoEvents()/lyricsEvents()`, `timeFromTick(tick, bpmSpeed)`, `tickFromTime(time, bpmSpeed)`, `firstBpm(file)` (static).
- Produces: harness protocol — input JSONL `{"op":"read","file":"<path>","seekFileChunkID":false}` / `{"op":"timeFromTick","file":...,"tick":<u32>,"bpmSpeed":0}` / `{"op":"tickFromTime","file":...,"time_ms":<i64>,"bpmSpeed":0}` / `{"op":"firstBpm","file":...}`; output JSONL per input: `read` → `{"ok":bool,"format":i32,"tracks":i32,"resolution":i32,"division":i32,"lyrics_b64":"<base64 UTF-8 of QString>","cursor":[i64...],"counts":{"all":n,"tempo":n,"lyrics":n,"controller":n,"program":n,"timesig":n},"events_b64":"<base64 of serialized event list>"}`; `timeFromTick` → `{"time_us":i64}`; `tickFromTime` → `{"tick":u32}`; `firstBpm` → `{"bpm":i32}`. Event list serialization: one line per event `{"tick":u32,"delta":u32,"track":i32,"channel":i32,"d1":i32,"d2":i32,"type":u8,"meta":u8,"data_b64":"..."}`. Base64 everywhere so TIS-620/UTF-8 differences can't be hidden by text encoding.

- [ ] **Step 1:** Write `oracle/midi_harness.cpp`: read JSONL from stdin, dispatch per op above, print JSONL to stdout. `read` failure prints `{"ok":false}` only. No GUI, no BASS, Qt5 core only (`QT -= gui`).
- [ ] **Step 2:** Write `oracle/make_fixtures.py` (python3, stdlib only) generating: `empty.mid` (invalid), `truncated.mid` (header only), `fmt0_ppq96.mid` (2 tracks, note events, SetTempo 120, TextEvent+Lyrics meta with Thai TIS-620 bytes incl. running status + varlen >0x7F), `fmt1_kar.mid` (kar: meta TextEvents starting `@T` + Lyrics events, SMPTE-30 division variant `smpte.mid`), `utf8.mid` (same as fmt0 with UTF-8 lyric bytes).
- [ ] **Step 3:** `make -C oracle` builds `oracle/midi_harness` (link `Qt5::Core`; `-fPIC`). Expected: builds clean.
- [ ] **Step 4:** Run harness over all fixtures; eyeball `read` ops return ok for valid files, `{"ok":false}` for empty/truncated. Commit harness + fixtures + Makefile.

### Task 4: Oracle spike — rust-anything vs. golden files

**Files:**
- Create/modify: `oracle/notes.md` (spike verdict), `oracle/golden/*.jsonl` (fallback output)

- [ ] **Step 1:** Attempt the gated path: `cd oracle && rust-anything record midi_harness` (and `rust-anything analyze .` first if record demands a project shape). Record in `oracle/notes.md`: what happened, exact commands, whether the JSONL contract is accepted.
- [ ] **Step 2:** If record works against the harness: keep recordings under `oracle/` and mark spike PASS. If it does not accept a custom executable: generate golden files — `python3 oracle/run_golden.py` runs the harness on every fixture/op combination and writes `oracle/golden/<op>_<fixture>.jsonl`; golden files are committed and become the oracle. Either outcome is acceptable; the port must match whichever oracle exists.
- [ ] **Step 3:** Commit `oracle/notes.md` + golden files (if any). This decision gates everything below — do not proceed with ambiguity.

### Task 5: Port MidiFile parsing into rusty-core

**Files:**
- Create: `crates/rusty-core/src/types.rs`, `crates/rusty-core/src/parser.rs`
- Modify: `crates/rusty-core/src/lib.rs` (module declarations, `pub use`)
- Test: `crates/rusty-core/tests/midi_parse.rs`
- Create: `crates/rusty-core/tests/golden_runner.rs` helper (loads oracle golden, runs harness-equivalent ops via the Rust API)

**Interfaces:**
- Consumes: Task 3 harness protocol; Task 4 oracle (recordings or golden files).
- Produces (used by M2/M3 and later tasks):
  - `pub enum DivisionType { Invalid, Ppq, Smpte24, Smpte25, Smpte30Drop, Smpte30 }`
  - `pub enum EventType { NoteOff, NoteOn, NoteAftertouch, Controller, ProgramChange, ChannelAftertouch, PitchBend, Meta, SysEx, Invalid }`
  - `pub enum MetaType { SequenceNumber, TextEvent, CopyrightNotice, SequenceTrackName, InstrumentName, Lyrics, Marker, CuePoint, MidiChannelPrefix, EndOfTrack, SetTempo, SmpteOffset, TimeSignature, KeySignature, SequencerSpecific, Invalid }`
  - `pub struct MidiEvent { pub tick: u32, pub delta: u32, pub track: i32, pub channel: i32, pub data1: i32, pub data2: i32, pub event_type: EventType, pub meta_type: MetaType, pub data: Vec<u8> }`
  - `pub struct MidiFile { ... }` with `pub fn read(path: &Path, seek_file_chunk_id: bool) -> Result<MidiFile, MidiError>`, accessors `format_type()`, `number_of_tracks()`, `resolution()`, `division_type()`, `lyrics(&self) -> String`, `lyrics_cursor(&self) -> Vec<i64>`, `events()/tempo_events()/lyrics_events()/controller_events()/program_change_events()/time_signature_events() -> &[MidiEvent]`, `pub fn first_bpm(path: &Path) -> i32`.
  - Decoding rule: meta text bytes that are valid UTF-8 → as-is; otherwise TIS-620 table decode (same table Qt uses).

- [ ] **Step 1: Write the failing test** `tests/midi_parse.rs`: `canon_equality` — for each valid fixture, construct `MidiFile` in Rust, serialize with the exact Task 3 event schema + summary struct, and assert byte-equality against the oracle output for the same fixture/op (base64 lyrics, cursor, counts, event list). Plus `malformed_file_returns_false` (empty.mid, truncated.mid → `Err(MidiError::Read(_))`, no panic).
- [ ] **Step 2: Run it.** `cargo test -p rusty-core --test midi_parse` → FAIL (types/parser missing).
- [ ] **Step 3: Implement** `types.rs` + `parser.rs` on `midly`: parse SMF, replay midly events into the original's flat event list semantics (tick/delta/track/channel/data1/data2, running status emerges from varlen deltas), collect the six event vectors, assemble `lyrics` (concatenation order and rules copied from original `MidiFile.cpp` `fLyrics` logic) and `lyrics_cursor` (one entry per lyric event), plus TIS-620 decode table (~96 entries) for non-UTF-8 bytes.
- [ ] **Step 4: Run test.** Expected: PASS for every fixture, byte-exact vs oracle.
- [ ] **Step 5:** If gated path (Task 4 PASS branch): also run `rust-anything diff`/`gate` on the ported crate. Commit `feat: port MidiFile parsing, oracle-matched`.

### Task 6: Port tick/time math

**Files:**
- Modify: `crates/rusty-core/src/parser.rs` (or new `crates/rusty-core/src/time.rs` if it keeps files focused)
- Test: `crates/rusty-core/tests/midi_time.rs`

**Interfaces:**
- Consumes: `MidiFile` + tempo events from Task 5; harness ops `timeFromTick`/`tickFromTime`.
- Produces: `MidiFile::{ time_from_tick(tick: u32, bpm_speed: i32) -> f64 (seconds) , tick_from_time(time_s: f64, bpm_speed: i32) -> u32, tick_from_time_ms(ms: i64, bpm_speed: i32) -> u32, tick_from_beat(beat: f32) -> u32, beat_from_tick(tick: u32) -> f32, tick_from_bar(bar: i32) -> u32, bar_from_tick(tick: u32) -> i32, bar_count(&self) -> i32 }` — float math must reproduce the original's float arithmetic within the oracle tolerance (`--float-tolerance 1e-6` if gated).

- [ ] **Step 1: Write the failing test** `tests/midi_time.rs`: for every fixture + a grid of ticks (0, resolution, resolution*4, 100000) and bpmSpeed ∈ {0, 5, -5}, assert Rust `time_from_tick`/`tick_from_time` match oracle `time_us`/`tick` (exact for tick outputs; 1e-6 relative for seconds). Plus `smpte_division_time` for smpte.mid.
- [ ] **Step 2: Run it.** FAIL.
- [ ] **Step 3: Implement** tempo-map walk identical to original `timeFromTick`/`tickFromTime` (copy the arithmetic structure from `MidiFile.cpp`, translating to f64).
- [ ] **Step 4: Run.** PASS across the grid. Commit `feat: port tick/time math, oracle-matched`.

### Task 7: CLI dump tool + M1 close-out

**Files:**
- Create: `crates/rusty-core/src/bin/dump-midi.rs` (arg: file path; prints the Task 3 JSONL summary + event lines for the parsed file)
- Modify: `README.md` (usage line)

- [ ] **Step 1:** Implement `dump-midi.rs` printing the same JSONL schema the harness emits (so future files can be oracle-checked by diffing `midi_harness` vs `dump-midi` directly).
- [ ] **Step 2:** Verify: `diff <(oracle/midi_harness < ops.txt) <(cargo run -q -p rusty-core --bin dump-midi <file>)` is empty for all valid fixtures (drive both from a tiny `ops.txt` of `read` lines; the harness reads stdin, dump-midi reads argv — wrap comparison in `oracle/diff_dump.sh`).
- [ ] **Step 3:** `cargo test --workspace` green; `cargo clippy --workspace -- -D warnings` clean. Commit `feat: dump-midi CLI closes M1`.

## Notes for executors

- `resorution()` [sic] is the original's spelling of the resolution accessor — the Rust port uses `resolution()`; the mismatch is intentional.
- The TIS-620 table must match Qt's codec, not Windows CP874, for bytes 0x80–0xA0 (Qt maps undefined slots differently). Fixture lyrics must include at least one byte in that range; the golden compare catches divergence.
- Never decode lyric bytes with the system locale — the oracle was pinned for exactly this trap (spec: Builder-check resolutions).
- Speed is irrelevant (learning project); `worth-it` is not part of M1.
