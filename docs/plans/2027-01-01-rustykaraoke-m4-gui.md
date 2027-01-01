# RustyKaraoke M4 — GUI (egui + cosmic-text LyricCanvas + playback integration) — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A usable karaoke GUI: song browser over the NCN/SQLite database, transport controls driving rusty-audio's PlayerCore, and a Thai/English lyric canvas with per-syllable progressive highlight synced to the sample clock.

**Architecture:** New crate `rusty-ui` (egui/eframe shell + cosmic-text shaping) plus a new pure module `rusty-core/src/karaoke.rs` that maps parsed MIDI lyrics/cursor bars onto PlayerCore's sample clock (pure, unit-tested; the GUI stays a thin painter). Playback runs on a dedicated thread owning `PlayerCore` (cpal callback via M3's `run_cpal`), UI talks to it through `mpsc<Command>` + shared state snapshots.

**Tech Stack:** `eframe`/`egui` (current stable via cargo add), `cosmic-text` (+ `fontdb`), bundled Thai font (Kanit or Sarabun, OFL — commit the .ttf), rusty-core, rusty-audio.

**Spec:** `docs/superpowers/specs/2026-12-31-rustykaraoke-design.md` (§GUI: egui + cosmic-text CHOSEN; §Architecture: rusty-ui responsibilities).

## Global Constraints

- Same as M1-M3 (GPLv3, WSL primary dev, Windows `cargo check`, no closed-source deps).
- Fonts are OFL-licensed — committing the .ttf is fine; record the license header in a NOTICE next to the font file.
- WSLg display: eframe/winit windows must open on the user's screen (spike proves this before anything else).
- Audio thread rules from M3 stand: `RUSTYKARAOKE_BUFFER_MS` default 1000, `pick_output()` rate decides the PlayerCore sample rate, `std::process::exit` on quit (Stream drop hangs on WSLg).

## Ruling: karaoke.rs is NOT oracle-gated

The spec oracle-gates pure ports of the original. The CUR tick semantics were already
byte-exact in M2 (`readCurFile`). What M4 adds — mapping those ticks onto **our**
PlayerCore sample clock and computing highlight progress — has no original counterpart
(the original times its display against BASS). So karaoke.rs is pinned by our own unit
tests like M3 (MockSynth-style discipline), with readCurFile/readLyrics feeding it
byte-exact data. Recorded here so the reviewer doesn't ask for an oracle that the
domain doesn't admit.

## Review Focus

1. **Thai shaping on the canvas** — combining marks (สระ/วรรณยุกต์) must stack correctly on
   the glyph cluster being highlighted; wrong shaping = marks floating after the cluster.
   Pinned visually by the Task 1 spike (owner confirms) and re-checked on the first real song (Task 6).
2. **Lyric/cursor desync** — highlight must follow `cursor_seconds()`, not wall-clock;
   pause must freeze the highlight; seek must snap it. Pinned by karaoke.rs unit tests
   (Task 2: highlight_from_cursor with pause/seek samples).
3. **UI thread vs audio thread** — the UI must never lock PlayerCore's audio Mutex for
   rendering; commands go through a channel and snapshots through an Arc<RwLock> updated
   by the playback thread at most every 50 ms. Pinned by a Task 5 unit test that
   drives the snapshot pump without cpal.
4. **Empty/short lyric songs** — instrumentals (no lyric events) and songs whose first
   syllable starts > 10 s in must render an empty canvas without panicking. Pinned by
   Task 2 unit tests (empty lyric file; late-first-syllable fixture).
5. **Real NCN data** — their real collection (letter subdirs, Thai names, CP874 text,
   missing .lyr/.cur files) must not crash the browser or lyric view; missing files are
   skipped like the original. Pinned by Task 6 manual smoke (owner-confirmed) and the
   M2 golden suite remaining green.

---

### Task 1: Spike — egui window on WSLg + Thai shaping via cosmic-text

**Files:**
- Create: `crates/rusty-ui/` (scaffold, workspace member), `crates/rusty-ui/src/bin/ui-spike.rs`
- Create: `assets/fonts/` (Kanit Regular + Sarabun Regular .ttf from Google Fonts, OFL) + `assets/fonts/NOTICE.md`
- Create: `docs/spikes/2027-01-01-egui-wslg-thai.md`

**Interfaces:**
- Produces: proof that (a) an eframe window opens on WSLg, (b) cosmic-text shapes the Thai string "ครัวเรือน สวัสดี ๐็๊" correctly (combining marks stack), rendered through egui's `Painter` (vertices from cosmic-text glyph outlines via lyon or similar rasterization path — pick the smallest working approach in the spike and record it). Decision recorded for Task 4's painter approach.

- [ ] **Step 1:** Scaffold `rusty-ui` crate; `cargo add eframe egui cosmic-text fontdb` (current stables).
- [ ] **Step 2:** `ui-spike.rs`: open a window, load the bundled font into both egui fonts (UI chrome) and a cosmic-text FontSystem, lay out the Thai string, draw the shaped glyphs in a custom `Painter` call, one line static + one line with a moving highlight (animated progress). Include the same string in egui's own `Label` for comparison.
- [ ] **Step 3:** Run on WSLg; owner confirms Thai renders correctly (marks stack, no tofu) and the window opens on their screen. Record findings + the chosen rasterization approach + font choice in the spike doc. Commit (font + NOTICE included).

### Task 2: `rusty-core/src/karaoke.rs` — syllable/cursor timing map (pure, TDD)

**Files:**
- Create: `crates/rusty-core/src/karaoke.rs`; Test: `crates/rusty-core/tests/karaoke.rs`

**Interfaces:**
- Consumes: `MidiFile` (lyrics + cursor bars from M1/M2 parsers), sample rate, bpm_speed (same semantics as PlayerCore).
- Produces:
  - `pub struct Syllable { pub text: String, pub start_sample: u64, pub end_sample: u64, pub bar: u32 }` (bar = cursor bar index at that tick; instrumental syllables get bar from their tick's bar_from_tick).
  - `pub fn syllables(midi: &MidiFile, sample_rate: u32, bpm_speed: i32) -> Vec<Syllable>` — syllable i spans from its lyric tick to the next lyric tick (last one: until the previous file end or +1 s; empty when no lyric events).
  - `pub fn active_syllable(syllables: &[Syllable], cursor_sample: u64) -> Option<usize>` — binary search; None when before the first or after the last.
  - `pub fn highlight(syllables: &[Syllable], index: usize, cursor_sample: u64) -> f32` — fraction 0.0..=1.0 within the syllable, clamped.
- [ ] **Step 1: Write the failing tests** — fmt0-style fixture (parse the oracle fixture): expected syllable text (Thai, byte-exact via M1 codec), start/end samples from the same rounding rule as M3 (`round(t*rate)`), active/highlight math, empty-lyric file → empty vec, first syllable later than 10 s handled, pause/seek (same cursor → same result, pure function).
- [ ] **Step 2: Run → FAIL** (`karaoke` module missing). **Step 3: Implement.** **Step 4: Run → PASS** (add to `lib.rs`). **Step 5: Commit.**

### Task 3: `rusty-ui` shell — song browser + config + fonts

**Files:**
- Create: `crates/rusty-ui/src/app.rs` (eframe app state), `crates/rusty-ui/src/main.rs`
- Modify: `crates/rusty-core/src/config.rs` (add `soundfont_path` + `ncn_dir` fields if absent — read first)

**Interfaces:**
- Consumes: `Config` (rusty-karaoke.json), `SongDb::open` + `list_songs` (M2), Task 1 font loading.
- Produces: `RustyApp::new(config: Config) -> RustyApp` and the eframe run glue in `main.rs` (`crates/rusty-ui` binary `rusty-karaoke`); left panel = song list (name/artist from the DB), search box filters by substring (SQL LIKE via a `search` call), double-click / Enter = enqueue song (loads MIDI via `read_midi` + `ncn` paths, prepares a `LoadedSong { midi, title }` — playback itself lands in Task 5, so this task shows "selected" state only).
- [ ] **Step 1: Test** — config round-trip with the new fields (TDD on the pure part only: a `fn filter_songs(rows: &[SongRow], query: &str) -> Vec<usize>` helper, unit-tested).
- [ ] **Step 2: Implement** app shell: window opens (eframe), fonts registered (Task 1 approach), song list populated on startup from `SongDb::open(config)` (errors shown in a status line, never panic — no DB yet is fine). **Step 3: `cargo test` + owner runs `cargo run -p rusty-ui`** and sees their DB's songs. **Step 4: Commit.**

### Task 4: `LyricCanvas` — shaped lyric line painter with progressive highlight

**Files:**
- Create: `crates/rusty-ui/src/lyric_canvas.rs`

**Interfaces:**
- Consumes: cosmic-text shaped lines (Task 1 rasterization decision), `Syllable` + `active_syllable` + `highlight` (Task 2).
- Produces: `LyricCanvas::draw(painter: &egui::Painter, rect: Rect, state: &LyricCanvasState)` where `LyricCanvasState { shaped: ShapedLine, syllables: Vec<Syllable>, cursor_sample: u64 }`; paints the line dark, then the spoken prefix in bright color with glow up to the exact glyph/cluster boundary at `highlight()`. Colors and glow constants live in one `const` block.
- [ ] **Step 1:** Pure geometry helper `fn syllable_span(shaped: &ShapedLine, syllables: &[Syllable], index: usize) -> (f32, f32)` (fraction of the shaped width) — unit-test the fraction math headless (no egui needed): three-syllable synthetic shaped line, boundaries at cluster widths, clamping at 0/1.
- [ ] **Step 2:** Implement `draw` using the Task 1 spike's rasterization approach; visual result validated in Task 5/6 with the owner. **Step 3: `cargo test` + commit.**

### Task 5: Playback integration — audio thread, commands, lyric sync

**Files:**
- Create: `crates/rusty-ui/src/playback.rs`; Modify: `crates/rusty-ui/src/app.rs`

**Interfaces:**
- Consumes: `PlayerCore::new(Box<dyn Synth>, midi, rate, bpm_speed)`, `Command`, `pick_output`/`run_cpal_with_config` (M3), `RustySynthBackend::new(sf2, rate)`, Task 2/4 outputs.
- Produces: `PlaybackHandle { commands: mpsc::Sender<Command>, snapshot: Arc<RwLock<PlaybackSnapshot>> }`; `PlaybackSnapshot { playing: bool, cursor_seconds: f64, total_seconds: f64, syllables: Vec<Syllable>, title: String }`; `pub fn spawn(config: Config, midi: MidiFile) -> Result<PlaybackHandle, String>` — spawns a thread that builds the synth+PlayerCore at `pick_output`'s rate, starts `run_cpal_with_config`, drains commands with `try_recv` between renders, and refreshes the snapshot every ≤ 50 ms (cursor + syllables). UI side: play/pause button, seek slider bound to `total_seconds`, transpose ±, bpm ±, channel-mute 9-15 quick toggles, lyric canvas bound to `snapshot.cursor_seconds → active_syllable/highlight`.
- [ ] **Step 1: TDD the pump** — unit test (no cpal): a `Pump` struct `fn pump(player: &mut PlayerCore, rx: &mpsc::Receiver<Command>, snapshot: &RwLock<PlaybackSnapshot>)` — send Play via channel, call pump, assert snapshot.playing + cursor advances with MockSynth; send Pause → frozen; SeekMs → snapped. Test uses the mock by making `spawn`'s thread builder accept a synth factory `Box<dyn FnOnce(u32) -> Result<Box<dyn Synth>, String>>` (test passes a MockSynth factory; prod passes RustySynthBackend).
- [ ] **Step 2: Implement** spawn + UI controls. **Step 3: `cargo test` + commit.**

### Task 6: Real-NCN smoke + M4 close-out

**Files:**
- Modify: `README.md` (GUI usage section); nothing else new.

**Interfaces:**
- Consumes: everything; the owner's real data at `/mnt/ncn` (letter subdirs, Thai names) + their real `Database.db3` (import via M2 `import-db` if the config points at a fresh file).

- [ ] **Step 1:** Point config at the real DB (run `import-db` once into the configured path); launch the GUI, browse, search a Thai title, play a song — owner confirms: window opens, Thai browser text correct, lyric canvas highlights the right syllables in sync, transport controls respond, sound smooth (full song).
- [ ] **Step 2:** Owner confirms instrumental song shows empty canvas without crash.
- [ ] **Step 3:** Gates: `cargo test --workspace` (all pass), `cargo clippy --workspace -- -D warnings`, `cargo check -p rusty-core -p rusty-audio -p rusty-ui --target x86_64-pc-windows-gnu`, `oracle/diff_dump.sh` → ALL_MATCH. Record smoke results in the ledger. Commit.

## Notes for executors

- egui/cosmic-text versions: take current stable via `cargo add` (spike Task 1 pins what actually works on WSLg; record versions in the spike doc).
- The audio path MUST reuse M3's `pick_output`/`run_cpal_with_config` — no new audio code in M4.
- All Thai text through M2's byte-exact codec (`readLyrics`/`readCurFile`) — never let egui's default font load a non-Thai fallback silently; if tofu appears, the font load (Task 1) is the regression, not the data.
- `cursor_seconds()` is the only clock — no wall-clock timers for lyric sync.
- M4 does NOT include: VST support, background image themes, keyboard shortcut parity with the original, spectrum visualizer — M5 and later (spec lists them under rusty-ui but M4 ships the usable core: browse → play → synced lyrics).
