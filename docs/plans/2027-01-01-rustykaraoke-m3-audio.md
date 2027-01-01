# RustyKaraoke M3 — Audio: Synth + Sequencer + Realtime Player — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make RustyKaraoke play karaoke MIDI audibly on Windows/Linux/WSLg: a `Synth` trait with a rustysynth backend, a sample-accurate `Sequencer` driven by rusty-core's `MidiFile`, a realtime `Player` on cpal with transport commands (pause/seek/tempo/transpose/channel-mute), and a headless `play-midi` CLI.

**Architecture:** New crate `rusty-audio`. The sequencer is OUR code (the original's MidiSequencer/MidiPlayer are BASS-coupled — per spec, audio is NOT oracle-gated; behavior is pinned by our own unit tests with a mock synth). Timing uses rusty-core's tempo-map math (`time_from_tick(tick, bpm_speed)`), so key/tempo changes reuse the M1-verified semantics. The clock is the sample counter the audio callback advances — the UI (M4) reads it for lyric sync.

**Tech Stack:** `rustysynth` (SF2 synth, pure Rust), `cpal` (output), std `mpsc` for commands; rusty-core.

**Spec:** `docs/superpowers/specs/2026-12-31-rustykaraoke-design.md`

## Global Constraints

- Same as M1/M2 (GPLv3, no closed-source deps, WSL primary dev loop, Windows `cargo check`).
- No oracle gating for audio (spec: not comparable with BASS); every behavior here is pinned by unit tests with a `MockSynth` — never "sounds right".
- GM drum channel = **9** — never transposed (ruling; matches GM convention the original follows via channel 9 drumkits).
- Soundfonts are user-supplied (`--soundfont`); none are committed to the repo. Dev smoke uses any local SF2 (HandyKaraoke's Data folder, or a free one downloaded manually, e.g. TimGM6mb.sf2).
- Sample rate = whatever the output device gives; the synth is constructed AFTER the device is queried. No resampling in M3.

## Review Focus

1. Note-off pairing: every NoteOn must have its NoteOff dispatched even after pause/seek/tempo-change (no hanging notes). Pinned by Task 3 tests (seek mid-note; pause mid-note).
2. Seek repositions with no stale events: events before the new position must never fire; a note sounding at the seek target must be cut (`note_off_all`) — Task 3 test.
3. bpmSpeed change rebuilds the schedule while keeping the CURRENT TIME (not tick) — listener hears a continuous position, new tempo from now on. Task 3 test.
4. Transpose applies to channels ≠ 9 only, and affects events dispatched AFTER the change (not retroactively to sounding notes). Task 3 test.
5. Channel mute silences future events for that channel AND kills currently sounding ones (original's mute behavior). Task 3 test.
6. Sample-accurate dispatch: an event scheduled at second X must be applied at sample `round(X·rate)` inside the rendered block, not at a block boundary. Task 3 test.

---

### Task 1: Spike — WSLg audio out via cpal

**Files:**
- Create: `crates/rusty-audio/` (crate scaffold), `crates/rusty-audio/src/bin/audio-spike.rs`
- Create: `docs/spikes/2027-01-01-wslg-audio.md` (findings)

**Interfaces:**
- Produces: evidence for Task 4 — which cpal backend/device works on WSLg (host name, device name, sample rate, buffer size), whether a 440 Hz sine is audible, measured callback buffer size + jitter over ~10 s. Decision: `StreamConfig` parameters for Task 4.

- [ ] **Step 1:** Scaffold `rusty-audio` crate (workspace member); add `cpal`.
- [ ] **Step 2:** `audio-spike.rs`: enumerate hosts/devices (print host id, devices, default output, its supported configs), then render a 440 Hz sine (f32, stereo, same rate as the chosen config) through a cpal output stream for 2 s; print the callback's buffer length each invocation and the wall-clock jitter.
- [ ] **Step 3:** Run on WSLg; the owner listens and confirms the tone is audible. Record findings in `docs/spikes/2027-01-01-wslg-audio.md` (host/device/rate/buffer). If no device is found: install/inspect the ALSA↔PulseAudio bridge (e.g. `libasound2-plugins`, `asound.conf` pointing at the WSLg PipeWire socket) and retry; record exactly what made it work. Commit findings.

### Task 2: `Synth` trait + rustysynth backend

**Files:**
- Create: `crates/rusty-audio/src/synth.rs`; Test: `crates/rusty-audio/tests/synth.rs` (mock + backend wiring)

**Interfaces:**
- Consumes: rustysynth (`SoundFont::new`, `SynthesizerSettings::new(rate)`, `Synthesizer::new`, `note_on/note_off/control_change/program_change/pitch_bend/reset`, `render(&mut [f32], &mut [f32])`).
- Produces:
  - `pub trait Synth: Send { fn note_on(&mut self, channel: u8, key: u8, velocity: u8); fn note_off(&mut self, channel: u8, key: u8, velocity: u8); fn control_change(&mut self, channel: u8, controller: u8, value: u8); fn program_change(&mut self, channel: u8, program: u8); fn pitch_bend(&mut self, channel: u8, value: i32); fn note_off_all(&mut self, channel: u8, immediate: bool); fn reset(&mut self); fn render(&mut self, left: &mut [f32], right: &mut [f32]); }`
  - `pub struct MockSynth` (records method calls with sequence numbers; pub fields for test assertions)
  - `pub struct RustySynthBackend` — `pub fn new(soundfont_path: &Path, sample_rate: u32) -> Result<Self, String>`; `impl Synth`; `pitch_bend` maps 14-bit value to rustysynth's 0..16383 form; `note_off_all(ch, true)` → `reset_controls`? — implement via rustysynth channel reset + note-off calls per the docs; keep the mapping code commented with the docs reference.
- [ ] **Step 1: Write the failing test** — MockSynth records calls; a small `render_silence_then_tone` wiring test: `RustySynthBackend` can be constructed only with a real SF2 (skip-if-missing pattern: locate SF2 via env `RUSTYKARAOKE_SF2`; if absent, test asserts construction succeeds only when env set — `#[ignore]`-free but no-ops otherwise). MockSynth assertions pin the trait contract.
- [ ] **Step 2: Run → FAIL** (trait missing). **Step 3: Implement.** **Step 4: Run → PASS.** Commit.

### Task 3: `Sequencer` — sample-accurate event scheduling

**Files:**
- Create: `crates/rusty-audio/src/sequencer.rs`; Test: `crates/rusty-audio/tests/sequencer.rs`

**Interfaces:**
- Consumes: rusty-core `MidiFile` (events, tempo events, `time_from_tick(tick, bpm_speed)`), Task 2 `Synth`.
- Produces:
  - `pub enum EventKind { NoteOn { channel: u8, key: u8, velocity: u8 }, NoteOff { channel: u8, key: u8 }, Controller { channel: u8, controller: u8, value: u8 }, ProgramChange { channel: u8, program: u8 }, PitchBend { channel: u8, value: i32 } }`
  - `pub struct Sequencer { /* schedule */ }` with:
    - `Sequencer::new(midi: &MidiFile, bpm_speed: i32, sample_rate: u32) -> Sequencer` — schedule = all `EventType::NoteOn/NoteOff/Controller/ProgramChange/PitchBend` events at `sample = round(time_from_tick(tick, bpm_speed) as f64 * rate)`, in stable (tick, then original order) order; meta/sysex dropped. NoteOff derived like the original parser did (vel-0 NoteOn → NoteOff).
    - `pub fn next_event_at_or_after(&self, sample: u64) -> Option<usize>` (index), `pub fn event(&self, i: usize) -> (u64, &EventKind)`, `pub fn total_samples(&self) -> u64` (last event sample, min. 1 s of tail)
    - `pub fn set_transpose(&mut self, t: i32)`, `pub fn is_muted(&self, channel: u8) -> bool`, `pub fn set_channel_mute(&mut self, channel: u8, muted: bool)`
    - Dispatch (used by the player loop): `pub fn dispatch(&mut self, index: usize, sample: u64, synth: &mut dyn Synth)` — applies transpose (`key + transpose` clamped to 0..=127) to NoteOn/NoteOff on channels ≠ 9; skips (but still consumes) events of muted channels.
- [ ] **Step 1: Write the failing tests** (mock synth, the six Review Focus behaviors — scheduling order, sample-accurate offsets via a test loop that renders with MockSynth, seek cut, tempo-change continuity, transpose rules, mute rules).
- [ ] **Step 2: Run → FAIL.** **Step 3: Implement.** **Step 4: Run → PASS.** Commit.

### Task 4: `Player` — cpal stream + command state machine

**Files:**
- Create: `crates/rusty-audio/src/player.rs`, `crates/rusty-audio/src/lib.rs`; Test: `crates/rusty-audio/tests/player.rs`

**Interfaces:**
- Consumes: Task 2/3.
- Produces:
  - `pub enum Command { Play, Pause, SeekMs(i64), SetBpmSpeed(i32), SetTranspose(i32), SetChannelMute(u8, bool), Quit }`
  - `pub struct PlayerCore { ... }` — owns `Box<dyn Synth>` + `Sequencer` + cursor; testable WITHOUT cpal:
    - `PlayerCore::new(synth: Box<dyn Synth>, midi: &MidiFile, sample_rate: u32, bpm_speed: i32) -> PlayerCore`
    - `pub fn apply(&mut self, cmd: &Command)` — Play/Pause/SeekMs (repositions cursor, `note_off_all` on all channels, resets dispatch index)/SetBpmSpeed (rebuild schedule, keep current TIME)/SetTranspose/SetChannelMute (on mute: skip future + `note_off_all(ch, false)`)
    - `pub fn render_block(&mut self, left: &mut [f32], right: &mut [f32]) -> u64` — interleaves due events at their exact sample offsets (dispatch then render the gap), advances cursor; returns the new cursor; paused → renders silence and holds the cursor.
    - `pub fn cursor_samples(&self) -> u64`, `pub fn cursor_seconds(&self) -> f64`, `pub fn total_seconds(&self) -> f64`, `pub fn is_playing(&self) -> bool`, `pub fn finished(&self) -> bool` (cursor ≥ total and nothing left)
  - `pub fn run_cpal(player: &Arc<Mutex<PlayerCore>>) -> Result<cpal::Stream, String>` — thin: query default output device, pick a supported stereo config (from the Task 1 spike's decision), build stream whose callback calls `render_block`; errors reported via err_fn → stored.
- [ ] **Step 1: Write the failing tests** — command machine with MockSynth: pause holds cursor + silence; seek(ms) lands within 1 sample of ms·rate/1000; bpm-change keeps `cursor_seconds` continuous; finished() flips at end. No cpal in this test.
- [ ] **Step 2: Run → FAIL.** **Step 3: Implement.** **Step 4: Run → PASS.** Commit.

### Task 5: `play-midi` CLI + M3 close-out

**Files:**
- Create: `crates/rusty-audio/src/bin/play-midi.rs`; Modify: `README.md`

**Interfaces:**
- Consumes: Task 2-4; rusty-core `read_midi` (file must already be read; NCN/KAR lyric display is M4 — this CLI plays the MIDI side only).
- Produces: `play-midi --soundfont <sf2> [--transpose N] [--bpm-speed N] [--mute-ch CH]... <file.mid>` — plays to completion; stdin loop (single key + Enter): `space`=pause/resume, `+`/`-`=bpm ±5, `t`/`T`=transpose ±1, `m CH`=toggle mute, `s MS`=seek, `q`=quit; prints current position once a second. Exit 0 at end.
- [ ] **Step 1:** Implement CLI (args parsing by hand; no new deps).
- [ ] **Step 2:** Manual smoke on WSLg with the owner's SF2 (or a free SF2 placed locally): play a fixture .mid and a real karaoke .mid — audible, tempo/transpose/mute/seek respond. Record result in the ledger.
- [ ] **Step 3:** Gates: `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `cargo check -p rusty-core -p rusty-audio --target x86_64-pc-windows-gnu`, `oracle/diff_dump.sh` (regression). Commit.

## Notes for executors

- rustysynth's own `MidiFile`/`Synthesizer`-pair playback is NOT used — we feed events ourselves so tempo/transpose/mute/seek are ours (and the clock matches lyric timing in M4). Only the `Synthesizer` primitive API is used.
- `time_from_tick` returns f32 seconds (oracle-exact); convert via `as f64` when mapping to samples — do not "improve" the f32 math.
- The audio callback must be allocation-free and never block (command channel: `try_recv`).
- If cpal on WSLg needs the ALSA↔Pulse bridge from Task 1, encode the required system config in `docs/spikes/…` and reference it from the README before M4.
- This crate must not depend on `rusty-ui`; M4 imports it.
