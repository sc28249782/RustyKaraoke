# RustyKaraoke — Design Document

Date: 2026-12-31
Status: draft, awaiting owner approval

## Intent and why

Rewrite [HandyKaraoke](https://github.com/sc28249782/HandyKaraoke) (C++/Qt/BASS, Windows-only, GPLv3)
as a new Rust application named **RustyKaraoke**. This is a personal learning/entertainment project,
not a production migration. [rust-anything](https://github.com/erkamyaman/rust-anything) is used
**only as an oracle**: the original C++ code is recorded and replayed to verify that ported Rust
logic behaves identically. The UI and audio stack are a from-scratch Rust build.

Target platforms: **Windows, Linux, and WSL (WSLg)** — from day one.

## Goals

- Play karaoke MIDI files ( HandyKaraoke's file format: karaoke MIDI with embedded Thai lyrics +
  soundfonts, plus whatever audio files HandyKaraoke supports) using a pure-Rust stack.
- Lyric display tightly synchronized with MIDI playback, with per-syllable/progressive coloring
  and karaoke styling, for **Thai and English mixed text** rendered correctly (proper shaping,
  Thai combining marks/tones, sensible line wrapping).
- Song database (SQLite, same data the original stores), searchable song list.
- The interactive controls the original has: play/pause/seek, key transpose, tempo change,
  channel mute / drum pads, effects (echo/reverb-ish), settings/config persistence.
- A UI at least as customizable/beautiful as the original: animated backgrounds, glow/FX text,
  equalizer-like visuals.
- Each ported logic unit passes a rust-anything gate against the original recording.

## Non-goals

- Byte-identical audio output vs. BASS/BASSMIDI (different synth by design).
- 100% feature parity on day one (medley mode, DSA update-check, InnoSetup packaging come later).
- Windows installer/packaging pipeline beyond "cargo build produces a runnable binary".
- Supporting mobile/web.

## Anti-goals (would make this a failure)

- No closed-source runtime dependency in the audio path (no BASS).
- Losing correct Thai text rendering.
- App that only works on Windows.

## Constraints

- GPLv3: reading the original code makes RustyKaraoke a derivative → must ship as GPLv3.
- WSLg: display via Wayland/X11 works with winit; audio via PipeWire/PulseAudio (cpal).
- rust-anything supports C: the oracle path needs the original's classes compiled into small
  C++ harness executables (Qt headers only where needed; the ported units must be buildable
  without the GUI).
- Environment available for development: WSL2 Ubuntu (this machine); a Windows toolchain is
  available on the host if the harness cannot compile on Linux.

## Approaches considered

### Audio/Synth
1. **Rustysynth (pure Rust) — CHOSEN.** SF2 synthesizer in pure Rust, real-time, no FFI.
   Same Rust sequencer drives it; trade: sound differs from BASSMIDI, fewer built-in features.
2. FluidSynth via FFI — mature, better SF2 fidelity, but C library to build/link on every platform
   and its built-in sequencer is too rigid for karaoke seek/transpose/mute anyway. Rejected.
3. BASS/BASSFX via FFI — closest to the original but closed-source (anti-goal). Rejected.

A `Synth` trait abstracts the synth backend so FluidSynth could be added later as an alternate
backend without touching the sequencer or UI.

### GUI
1. **egui + cosmic-text — CHOSEN.** egui immediate-mode shell (free-form custom painting for glow,
   gradients, visualizer); cosmic-text (HarfRust shaping) shapes lyric lines for Thai/English,
   drawn as a custom canvas where per-syllable timing is fully under our control.
2. Slint — declarative, native look, but custom animated canvas work is harder. Rejected.
3. iced — cosmic-text natively, but custom canvas/animation ergonomics weaker than egui here. Rejected.
4. Tauri/web — perfect Thai text via the browser, but heavy and not a Rust-learning exercise. Rejected.

## Architecture

Cargo workspace `rusty-karaoke/` with three crates:

- **rusty-core** (no UI deps, no audio deps)
  - `midi`: MIDI parse → events (notes, lyrics/meta text, tempo map, channels). Port target of
    the original `Midi/` classes.
  - `karaoke`: lyric/timing extraction — map lyric syllables to note/time windows, highlight
    progress calculation. Port target of `Song.cpp` logic.
  - `songdb`: SQLite via `rusqlite`, schema compatible with the original song database +
    `update-database.sql`. Port target of `SongDatabase.cpp`.
  - `config`: settings load/save. Port target of `Config.cpp`.
  - Pure functions here are the rust-anything gate targets (record from C++ harness → port →
    diff → gate).

- **rusty-audio**
  - `Synth` trait; `rustysynth` backend driven by our own Rust sequencer (note-on/off,
    tempo, transpose, mute per channel — mirroring the original Midi/Song behavior).
  - Output via `cpal` callback → sample ring buffer shared with the UI clock.
  - Effects: rustysynth built-ins first; extra DSP (echo/chorus polish) via `fundsp` if wanted.
  - Clock: single source of truth (sample counter) that both audio thread and UI read →
    lyric sync is sample-accurate, not wall-clock.

- **rusty-ui** (egui + cosmic-text)
  - Main window: song list/search, transport controls, visualizer, settings dialog.
  - LyricCanvas custom widget: takes shaped cosmic-text layout + highlight position, paints
    progressive color sweep, glow, background FX (animated gradient / image background).
  - Fonts: bundle a Thai font (e.g., Sarabun/Kanit, matching THSarabunNew spirit) via
    `fontdb`; cosmic-text for lyric lines, egui's own text only for UI chrome in Latin/Thai
    where shaping is simple.

## Oracle plan (rust-anything)

1. Build thin C++ harnesses on a copy of the original repo: one `main()` per ported unit
   (`midi_harness`, `song_harness`, `songdb_harness`, `config_harness`) reading JSONL inputs
   and printing JSONL outputs, linking only the classes under test (no GUI mainloop).
2. `rust-anything record` each harness → recordings; `worth-it` optional (speed is not the goal).
3. Port each unit into `rusty-core`, `rust-anything build/diff/gate` until pass; keep recordings
   in-repo as regression assets.
4. UI/audio code is NOT gated (not comparable); it is covered by the repo's own unit tests.

## Scope decisions (owner, 2026-12-31)

Owner approved all recommended defaults. Day-one (v1) scope:

- Audio: rustysynth built-in effects + light DSP only.
- Song formats: .mid/.kar with embedded lyrics (TIS-620/CP874 + UTF-8) **and NCN**
  (Songs/{Song,Lyrics,Cursor}: .mid + .lyr + .cur) — NCN is the original's primary path and
  is treated as parity-critical. Assumption: the owner's collection uses NCN; if not, NCN
  moves to milestone 2.
- Data: fresh database + one-time import of the original's Database.db3; settings/config
  re-implemented (not byte-faithful).
- Soundfonts: single SF2/SF3 per synth instance.
- Windows: compiles + manual smoke test (native build on the host, occasional); WSLg is the
  primary dev loop. No day-one CI.
- HNK format, multi-soundfont mapping, 31-band EQ/bus mixer, MIDI-in, medley mode, VST
  hosting (dropped, not deferred), full Windows CI: **milestone backlog** — deferred until
  v1 works, then added one milestone at a time toward HandyKaraoke parity.

## What's left to the builder

- Exact crate versions, file layout inside each crate, error types, logging choice.
- Which soundfont files to bundle vs. load from the original's Data directory.
- Concrete widget layout and theming of the UI (owner wants beauty; iterate visually).
- Test granularity inside each crate beyond the gate targets.

## Builder-check resolutions (my calls, 2026-12-31)

- **Thai lyric encoding (pinned):** all non-UTF-8 lyric bytes are decoded as TIS-620/CP874
  regardless of platform; UTF-8-encoded .mid meta text is also accepted. The C++ oracle harness
  pins the same decoding (never relies on the Linux system codepage) so a Linux-recorded
  oracle cannot silently validate wrong decoding. Qt's `fromLocal8Bit` behavior on Thai
  Windows = CP874 is the semantic we reproduce.
- **Oracle mechanism:** before any port, a week-zero spike proves rust-anything can record a
  custom C++ JSONL harness (vs. its generated-bridge default). Fallback if it doesn't fit:
  golden-file tests generated from the harness outputs — same oracle value, no gating tool.

## Risks

- rustysynth SF2 fidelity gaps (unknown instruments/levels) — acceptable for a personal project;
  `Synth` trait keeps FluidSynth backend as escape hatch.
- cosmic-text → egui painting bridge needs hand-rolling (glyph rasterization into textures);
  moderate effort, contained in one widget.
- WSLg audio latency; test early with a sine/notes spike.
- Harness compilability on Linux (Qt/BASS headers) — if blocked, build harnesses on Windows.
