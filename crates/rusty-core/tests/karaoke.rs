//! M4 Task 2: karaoke.rs — per-char lyric/cursor timing map over the sample
//! clock (pure; feeds LyricCanvas). Semantics port LyricsWidget::setLyrics:
//! lines split on \n|\r\n|\r, empty lines get a " " + duplicated cursor
//! (original "บรรทัดว่าง" fixup), every char AND every line terminator
//! consumes one cursor tick. NOT oracle-gated (plan ruling) — behavior gate.

use rusty_core::karaoke::{active_syllable, highlight, lyric_lines};
use rusty_core::read_midi;
use std::path::Path;

const RATE: u32 = 48_000;

fn fmt0() -> rusty_core::MidiFile {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/fixtures/fmt0_ppq96.mid");
    read_midi(&p, false).expect("fixture parses")
}

#[test]
fn three_chars_three_syllables_with_cursor_bounds() {
    // tempo 120 (500000µs), res 96 → 1 beat = 0.5 s = 24000 samples.
    // tick 480 = 2.5 s = 120000 samples; tick 960 = 240000.
    let midi = fmt0();
    let lines = lyric_lines("กขค", &[480, 960, 1440], &midi, RATE, 0);
    assert_eq!(lines.len(), 1, "no newline → one display line");
    let s = &lines[0].syllables;
    assert_eq!(s.len(), 3);
    assert_eq!(s[0].text, "ก");
    assert_eq!(s[0].start_sample, 120_000, "tick 480 @120bpm");
    assert_eq!(s[0].end_sample, 240_000, "ends at next cursor tick 960");
    assert_eq!(s[1].start_sample, 240_000);
    assert_eq!(s[1].end_sample, 360_000);
    // last syllable: no next cursor → end = start + 1 beat (24000)
    assert_eq!(s[2].start_sample, 360_000);
    assert_eq!(s[2].end_sample, 384_000, "last: start + 1 beat (24000 @120bpm)");
    // bar numbers come from the original bar math (bar_from_tick)
    assert!(s[0].bar >= 0);
}

#[test]
fn line_terminator_consumes_one_cursor() {
    // "ก\nข": chars ก,ข + terminator \n consumes its own cursor between them.
    // cursors: [0, 480, 960, 1440] → ก:0→480, ( \n:480→960, no syllable),
    // ข:960→1440; last char end = start+24000.
    let midi = fmt0();
    let lines = lyric_lines("ก\nข", &[0, 480, 960, 1440], &midi, RATE, 0);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].syllables.len(), 1);
    assert_eq!(lines[0].syllables[0].start_sample, 0);
    assert_eq!(lines[0].syllables[0].end_sample, 120_000, "ends at the \\n cursor tick 480");
    assert_eq!(lines[1].syllables[0].start_sample, 240_000, "ข starts at tick 960");
}

#[test]
fn empty_line_becomes_space_with_duplicated_cursor() {
    // Original fixup: "ก\n\nข" → middle empty line becomes " " and the cursor
    // list grows by one inserted duplicate. Chars: ก \n " " \n ข = 5 cursor
    // consumes (4 originals + 1 inserted).
    let midi = fmt0();
    let lines = lyric_lines("ก\n\nข", &[0, 480, 960, 1440], &midi, RATE, 0);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1].syllables.len(), 1, "empty line → one space syllable");
    assert_eq!(lines[1].syllables[0].text, " ");
    assert_eq!(lines[2].syllables[0].start_sample, 360_000, "ข at tick 1440 = 3 s");
}

#[test]
fn fewer_cursors_than_chars_is_safe() {
    let midi = fmt0();
    // 3 chars, only 2 cursors: last char gets start-only, end = start + beat.
    let lines = lyric_lines("กขค", &[480, 960], &midi, RATE, 0);
    let s = &lines[0].syllables;
    assert_eq!(s.len(), 3);
    assert_eq!(s[1].start_sample, 240_000);
    assert_eq!(s[1].end_sample, 264_000, "no next cursor → +1 beat");
    assert_eq!(s[2].start_sample, 240_000, "missing cursor → repeats last");
}

#[test]
fn active_and_highlight_math() {
    let midi = fmt0();
    let lines = lyric_lines("กขค", &[480, 960, 1440], &midi, RATE, 0);
    let s: Vec<_> = lines[0].syllables.iter().collect();
    assert_eq!(active_syllable(&s, 119_999), None, "before first syllable");
    assert_eq!(active_syllable(&s, 120_000), Some(0));
    assert_eq!(active_syllable(&s, 239_999), Some(0));
    assert_eq!(active_syllable(&s, 240_000), Some(1));
    assert_eq!(active_syllable(&s, 500_000), None, "past the last syllable");
    // highlight: 240000..240000..300000 within syllable 0 (120k..240k)
    assert!((highlight(&s, 0, 180_000) - 0.5).abs() < 0.001);
    assert_eq!(highlight(&s, 0, 120_000), 0.0);
    assert_eq!(highlight(&s, 0, 240_000), 1.0);
    assert!((highlight(&s, 1, 300_000) - 0.5).abs() < 0.001);
    // clamped outside
    assert_eq!(highlight(&s, 0, 0), 0.0);
    assert_eq!(highlight(&s, 0, 999_999), 1.0);
}

#[test]
fn embedded_kar_lyrics_route_through_the_same_function() {
    // The .mid fixture's own lyrics + lyricsCursor feed the same math
    // (original: setLyrics(midiFile->lyrics(), midiFile->lyricsCursor())).
    let midi = fmt0();
    let lyrics = midi.lyrics().to_string();
    let cursors: Vec<i64> = midi.lyrics_cursor().to_vec();
    let lines = lyric_lines(&lyrics, &cursors, &midi, RATE, 0);
    let total: usize = lines.iter().map(|l| l.syllables.len()).sum();
    assert!(total > 0, "embedded lyrics must produce syllables");
}

#[test]
fn no_lyrics_is_empty_and_does_not_panic() {
    let midi = fmt0();
    let lines = lyric_lines("", &[], &midi, RATE, 0);
    // original: empty lyrics → two empty lines with no syllables
    assert!(lines.iter().all(|l| l.syllables.is_empty()));
    let s: Vec<_> = Vec::new();
    assert_eq!(active_syllable(&s, 1_000), None);
}

#[test]
fn late_first_syllable_is_fine() {
    let midi = fmt0();
    // first cursor far in the future (tick 9600 = 100 beats = 50 s @120bpm)
    let lines = lyric_lines("กข", &[9_600, 10_080], &midi, RATE, 0);
    let s: Vec<_> = lines[0].syllables.iter().collect();
    assert_eq!(s[0].start_sample, 2_400_000);
    assert_eq!(active_syllable(&s, 100_000), None);
}
