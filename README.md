# RustyKaraoke

Karaoke player in pure Rust — a from-scratch rewrite of
[HandyKaraoke](https://github.com/sc28249782/HandyKaraoke) (C++/Qt/BASS) as a
learning/entertainment project. MIDI parsing, lyric timing and the song database
are ported from the original and verified with
[rust-anything](https://github.com/erkamyaman/rust-anything) against recorded
behavior. Licensed GPL-3.0 (derivative work of HandyKaraoke, GPLv3).

Spec: `../docs/superpowers/specs/2026-12-31-rustykaraoke-design.md`

## Build

```
cargo build --workspace
cargo run -p rusty-core --bin dump-midi <file.mid>     # M1: parse a MIDI file (oracle-format)
cargo run -p rusty-core --bin import-db old.db3        # M2: import existing HandyKaraoke Database.db3
cargo run -p rusty-core --bin list-songs [db]          # M2: list songs as JSONL
cargo run -p rusty-audio --bin play-midi -- --soundfont my.sf2 song.mid
                                                       # M3: audible karaoke playback
```

Playback controls (press Enter after each): space=pause/resume, +/- bpm ±5,
t/T transpose ±1, m CH mute toggle, s MS seek, q quit. Requires any SF2
soundfont (HandyKaraoke's or a free one, e.g. TimGM6mb.sf2).

Audio on WSLg: the output prefers the ALSA `pulse` PCM at 44.1 kHz (the RDP
sink's native rate — resampling at the wrong rate glitches) with a fixed
1000 ms callback buffer; `RUSTYKARAOKE_BUFFER_MS=<ms>` overrides the buffer
size (lower = lower latency, more underrun-prone). Known platform limits:
realtime audio through WSLg's RDP bridge can still glitch (wslg#684); for
best fidelity export audio via Windows-native players instead.

Songs: NCN (Songs/{Song,Cursor,Lyrics} with .mid + .cur + .lyr in TIS-620),
embedded-lyric .mid/.kar. Song database is SQLite, schema-compatible with
HandyKaraoke's Database.db3.

## GUI (M4)

`cargo run -p rusty-ui --bin rusty-karaoke` (from the directory holding
`rusty-karaoke.json`) opens the karaoke window: Thai song browser with search
over the SQLite database, click a song to play (soundfont from
`soundfont_path`), transport controls (play/pause, ±5 s seek, bpm ±5,
transpose ±), and a Thai/English lyric canvas with per-character progressive
highlight synced to the audio sample clock. Built on eframe/egui 0.38 (glow)
+ cosmic-text 0.19; bundled fonts Kanit/Sarabun (OFL, see
crates/rusty-ui/assets/fonts/NOTICE.md).

Build a fresh song database from an NCN tree:
`cargo run -p rusty-core --bin rebuild-ncn <Database.db3> <NCN root> <KAR root>`
