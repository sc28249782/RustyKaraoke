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
cargo run -p rusty-core --bin dump-midi <file.mid>   # from M1 on
```
