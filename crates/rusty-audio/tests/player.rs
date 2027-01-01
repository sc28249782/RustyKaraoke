//! M3 Task 4: PlayerCore command state machine — no cpal, MockSynth only.
//! Pins the Review Focus transport behaviors.

use rusty_audio::player::{Command, PlayerCore};
use rusty_audio::synth::MockSynth;
use rusty_core::read_midi;
use std::path::Path;

const RATE: u32 = 48_000;

fn fixture(name: &str) -> rusty_core::MidiFile {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/fixtures").join(name);
    read_midi(&p, false).expect("fixture parses")
}

fn core() -> PlayerCore {
    PlayerCore::new(Box::new(MockSynth::new()), fixture("fmt0_ppq96.mid"), RATE, 0)
}

#[test]
fn play_advances_cursor_and_pause_holds_it() {
    let mut p = core();
    assert!(!p.is_playing());
    p.apply(&Command::Play);
    assert!(p.is_playing());
    let block = RATE as usize / 2; // 0.5 s
    p.render_block(&mut vec![0.0f32; block], &mut vec![0.0f32; block]);
    let after_play = p.cursor_samples();
    assert_eq!(after_play, 24_000);
    p.apply(&Command::Pause);
    p.render_block(&mut vec![0.0f32; block], &mut vec![0.0f32; block]);
    assert_eq!(p.cursor_samples(), after_play, "paused cursor must not move");
}

#[test]
fn seek_lands_within_one_sample_and_cuts_sounding_notes() {
    let mut p = core();
    p.apply(&Command::Play);
    // advance past the first note (0.5 s)
    p.render_block(&mut vec![0.0f32; RATE as usize], &mut vec![0.0f32; RATE as usize]);
    let cuts_before = p.cut_count();
    p.apply(&Command::SeekMs(1_200)); // 1.2 s → between notes
    assert!(
        (p.cursor_samples() as i64 - 57_600).abs() <= 1,
        "1.2 s = 57 600 samples, got {}",
        p.cursor_samples()
    );
    assert_eq!(
        p.cut_count(),
        cuts_before + 16,
        "seek cuts all 16 channels (note_off_all per channel)"
    );
}

#[test]
fn bpm_speed_clamps_before_tempo_hits_zero() {
    let mut p = core();
    p.apply(&Command::Play);
    p.apply(&Command::SetBpmSpeed(-125)); // 120 - 125 < 0 → must clamp (review I1)
    assert!(
        p.bpm_speed() + 120 > 0,
        "clamped speed must keep the default tempo positive: {}",
        p.bpm_speed()
    );
    // Rendering past the clamped schedule must never panic (non-monotonic
    // schedule used to underflow (at - pos) here).
    for _ in 0..20 {
        p.render_block(&mut vec![0.0f32; 4800], &mut vec![0.0f32; 4800]);
    }
}

#[test]
fn bpm_change_keeps_current_time_continuous() {
    let mut p = core();
    p.apply(&Command::Play);
    p.render_block(&mut vec![0.0f32; RATE as usize], &mut vec![0.0f32; RATE as usize]);
    let t_before = p.cursor_seconds(); // 1.0 s
    p.apply(&Command::SetBpmSpeed(60)); // all tempi ×1.5
    let t_after = p.cursor_seconds();
    assert!(
        (t_before - t_after).abs() < 1.0 / (RATE as f64),
        "cursor time must survive a schedule rebuild: {t_before} vs {t_after}"
    );
}

#[test]
fn transpose_and_mute_route_through_commands() {
    let mut p = core();
    p.apply(&Command::Play);
    p.apply(&Command::SetTranspose(2));
    p.apply(&Command::SetChannelMute(5, true));
    assert_eq!(p.transpose(), 2);
    assert!(p.is_muted(5));
    assert!(!p.is_muted(0));
    p.apply(&Command::SetChannelMute(5, false));
    assert!(!p.is_muted(5));
}

#[test]
fn finished_flips_after_total() {
    let mut p = core();
    p.apply(&Command::Play);
    // total ≈ 4.417 s; render 6.5 s in 0.5 s blocks
    for _ in 0..13 {
        p.render_block(&mut vec![0.0f32; RATE as usize / 2], &mut vec![0.0f32; RATE as usize / 2]);
    }
    assert!(p.finished(), "must finish after rendering past total");
}

#[test]
fn cursor_freezes_at_total_when_song_ends() {
    // Owner report: elapsed time kept counting past the song total after the
    // end — the cursor advanced with every silent callback block.
    let mut p = core();
    p.apply(&Command::Play);
    // total ≈ 4.417 s; render 6.5 s in 0.5 s blocks (more than enough)
    for _ in 0..13 {
        p.render_block(&mut vec![0.0f32; RATE as usize / 2], &mut vec![0.0f32; RATE as usize / 2]);
    }
    let total_samples = p.cursor_samples();
    assert!(
        p.finished(),
        "song must report finished"
    );
    // More blocks after the end must NOT move the cursor.
    p.render_block(&mut vec![0.0f32; RATE as usize], &mut vec![0.0f32; RATE as usize]);
    p.render_block(&mut vec![0.0f32; RATE as usize], &mut vec![0.0f32; RATE as usize]);
    assert_eq!(
        p.cursor_samples(),
        total_samples,
        "cursor must freeze exactly at the song total"
    );
    assert!(!p.is_playing(), "ended song drops to the paused state");
    assert!(
        (p.cursor_seconds() - p.total_seconds()).abs() < 1.0 / (RATE as f64),
        "elapsed time stops at the total"
    );
}
