//! Karaoke lyric timing: per-character syllables mapped onto the sample clock.
//! Port of the original Widgets/LyricsWidget::setLyrics line/cursor semantics
//! (lines split on \n|\r\n|\r; every char AND every line terminator consumes
//! one cursor tick; empty lines become a " " with a duplicated cursor — the
//! original "บรรทัดว่าง" fixup). Timing = the cursor ticks through the
//! oracle-pinned tempo map (time_from_tick), highlight math is ours (not
//! oracle-gated: plan ruling — the original times against BASS, not us).
//! Char-counting assumption: QString::length() counts UTF-16 units; our
//! chars().count() is identical for BMP-only lyrics (all real NCN/KAR data —
//! astral chars like emoji would be off-by-one, accepted for this scope).

use crate::parser::MidiFile;

#[derive(Debug, Clone, PartialEq)]
pub struct Syllable {
    pub text: String,
    pub start_sample: u64,
    pub end_sample: u64,
    /// Original bar number at the syllable's start tick (bar_from_tick).
    pub bar: u32,
}

/// A display row (one per original lyric line).
#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    pub syllables: Vec<Syllable>,
}

fn split_lines(lyrics: &str) -> Vec<String> {
    // QRegExp("\n|\r\n|\r") split semantics: any of the three terminators
    // splits; \r\n is consumed as one terminator (regex alternation order
    // matters: \r\n must win over bare \r).
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut chars = lyrics.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                lines.push(std::mem::take(&mut cur));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    lines.push(cur);
    lines
}

/// Builds display lines + per-character syllables from a lyrics string and
/// per-character cursor ticks (ticks → samples via time_from_tick).
pub fn lyric_lines(
    lyrics: &str,
    cursor_ticks: &[i64],
    midi: &MidiFile,
    sample_rate: u32,
    bpm_speed: i32,
) -> Vec<LyricLine> {

    if lyrics.is_empty() {
        // Original: two empty lines, no syllables.
        return vec![LyricLine { syllables: vec![] }, LyricLine { syllables: vec![] }];
    }

    let mut lines = split_lines(lyrics);
    let mut cursors = cursor_ticks.to_vec();

    // Original "บรรทัดว่าง" fixup — ported verbatim.
    let mut index = 0usize;
    for l in lines.iter_mut() {
        index += l.chars().count() + 1;
        if !l.is_empty() {
            continue;
        }
        if index >= cursors.len() {
            break;
        }
        *l = " ".to_string();
        let dup = cursors.get(index).copied().unwrap_or(0);
        cursors.insert(index, dup);
        index += 1;
    }

    let tick_to_sample = |tick: i64| -> u64 {
        (midi.time_from_tick(tick.clamp(0, i32::MAX as i64) as u32, bpm_speed) as f64
            * sample_rate as f64)
            .round() as u64
    };

    let mut out = Vec::with_capacity(lines.len());
    let mut ci = 0usize; // global char/terminator cursor index
    for line in lines {
        let mut syllables = Vec::new();
        for ch in line.chars() {
            let start_tick = *cursors.get(ci).unwrap_or_else(|| {
                cursors.last().unwrap_or(&0)
            });
            let end_tick = *cursors.get(ci + 1).unwrap_or(&(start_tick + beat_tick(midi)));
            let start_sample = tick_to_sample(start_tick);
            let end_sample = tick_to_sample(end_tick).max(start_sample);
            syllables.push(Syllable {
                text: ch.to_string(),
                start_sample,
                end_sample,
                bar: midi.bar_from_tick(start_tick.clamp(0, i32::MAX as i64) as u32) as u32,
            });
            ci += 1;
        }
        // The line terminator consumes one cursor tick (original index += len+1).
        ci += 1;
        out.push(LyricLine { syllables });
    }
    out
}

/// 1-beat duration in ticks (1 beat = `resolution` ticks by definition, PPQ).
fn beat_tick(midi: &MidiFile) -> i64 {
    midi.resolution() as i64
}

/// Index of the syllable whose [start, end) contains `cursor_sample`.
/// Pure — pause/seek come for free because the caller passes the player's
/// own cursor.
pub fn active_syllable(syllables: &[&Syllable], cursor_sample: u64) -> Option<usize> {
    if syllables.is_empty() {
        return None;
    }
    // partition point on start_sample: last index with start <= cursor
    let idx = syllables.partition_point(|s| s.start_sample <= cursor_sample);
    if idx == 0 {
        return None;
    }
    let s = &syllables[idx - 1];
    if cursor_sample < s.end_sample {
        Some(idx - 1)
    } else {
        None // in a gap between syllables
    }
}

/// Fraction 0.0..=1.0 through syllable `index` at `cursor_sample` (clamped).
pub fn highlight(syllables: &[&Syllable], index: usize, cursor_sample: u64) -> f32 {
    let Some(s) = syllables.get(index) else { return 0.0 };
    if s.end_sample <= s.start_sample {
        return 1.0;
    }
    let t = cursor_sample as f64;
    ((t - s.start_sample as f64) / (s.end_sample - s.start_sample) as f64)
        .clamp(0.0, 1.0) as f32
}
