# RustyKaraoke

Karaoke player in pure Rust — a from-scratch rewrite of
[HandyKaraoke](https://github.com/sc28249782/HandyKaraoke) (C++/Qt/BASS) as a
learning/entertainment project. MIDI parsing, lyric timing and the song database
are ported from the original and verified with
[rust-anything](https://github.com/erkamyaman/rust-anything) against recorded
behavior. Licensed GPL-3.0 (derivative work of HandyKaraoke, GPLv3).

| Milestone | Scope | Status |
|---|---|---|
| M1 | MIDI parser (format 0/1, .kar) + tick/time math | ✅ byte-exact vs C++ oracle |
| M2 | NCN/KAR song database, TIS-620 codecs, config | ✅ oracle ALL_MATCH, 498 golden cases |
| M3 | Audio engine (rustysynth + cpal), `play-midi` CLI | ✅ playback works on WSLg |
| M4 | GUI (egui): song browser, transport, lyric canvas | ✅ working baseline (see Known limitations) |
| M5 | GUI rebuild with qtbridge-rust reusing original Qt code | 🚧 branch `qtbridge-gui` |

Design spec: [`docs/specs/2026-12-31-rustykaraoke-design.md`](docs/specs/2026-12-31-rustykaraoke-design.md).
Milestone plans live under [`docs/plans/`](docs/plans/).
Owner-confirmed defects and their fixes are logged in
[`docs/troubleshooting.md`](docs/troubleshooting.md) (ภาษาไทย).

## Build & run

```
cargo build --workspace
cargo run -p rusty-core --bin dump-midi <file.mid>     # M1: parse a MIDI file (oracle-format)
cargo run -p rusty-core --bin import-db old.db3        # M2: import existing HandyKaraoke Database.db3
cargo run -p rusty-core --bin list-songs [db]          # M2: list songs as JSONL
cargo run -p rusty-core --bin rebuild-ncn <Database.db3> <NCN root> <KAR root>
cargo run -p rusty-audio --bin play-midi -- --soundfont my.sf2 song.mid   # M3: CLI playback
cargo run -p rusty-ui --bin rusty-karaoke                                 # M4: GUI
```

`play-midi` controls (press Enter after each): space=pause/resume, +/- bpm ±5,
t/T transpose ±1, m CH mute toggle, s MS seek, q quit.

## GUI (M4)

Run from the directory holding `rusty-karaoke.json` (see
`rusty-karaoke.example.json`). Type in the search box to filter the song
database incrementally (only the first 150 matches are listed); the list
renders with Thai text via Kanit. Start a song by double-clicking a row, or
from the keyboard: **ArrowDown/ArrowUp** cycles the selection, **Enter**
starts it. Transport controls sit under the search box: play/pause, ±5 s
seek, bpm ±5, transpose ±1, stop. The lyric canvas shows the active line
(readable in base ink, sung prefix repainted gold, karaoke-style) and the
next line dim below, synced to the audio sample clock.

Stack: eframe/egui 0.38 (glow) + cosmic-text 0.19 (`Shaping::Advanced`) +
swash glyph rasterization; bundled fonts Kanit/Sarabun (OFL, see
`crates/rusty-ui/assets/fonts/NOTICE.md`).

### Known limitations (M4 baseline)

- Lyric highlight sweep is not owner-quality yet; mouse hover over the
  lyric area can also stutter audio (egui repaint + 1 s cpal buffer
  interaction). A GUI rebuild on
  [qtbridge-rust](https://github.com/qt/qtbridge-rust) — reusing the
  original HandyKaraoke Qt widgets — is the chosen fix (M5).
- Realtime audio through WSLg's RDP bridge can still glitch (wslg#684);
  the engine prefers the ALSA `pulse` PCM at 44.1 kHz with a fixed
  1000 ms callback buffer, `RUSTYKARAOKE_BUFFER_MS=<ms>` overrides the
  buffer size.

## Data formats

- **NCN**: `Songs/{Song,Cursor,Lyrics}/` with `.mid` + `.cur` + `.lyr`
  (TIS-620 / CP874 lyric text).
- **KAR**: embedded-lyric `.mid` / `.kar` files.
- Database: SQLite, schema-compatible with HandyKaraoke's `Database.db3`.
- Soundfont: any `.sf2` (HandyKaraoke's or a free one, e.g. TimGM6mb.sf2).

## Development

```
cargo test --workspace                  # 61 tests incl. golden cases
cargo clippy --workspace -- -D warnings
cargo check -p rusty-core -p rusty-audio -p rusty-ui --target x86_64-pc-windows-gnu
bash oracle/diff_dump.sh                # C++ vs Rust oracle: ALL_MATCH
```

The oracle (C++ harnesses in `oracle/`) records the original HandyKaraoke's
behavior and diffs the Rust implementation against it; parser/database
changes must stay ALL_MATCH.
