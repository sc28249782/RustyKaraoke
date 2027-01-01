//! M4 Task 5: the playback pump — command channel → PlayerCore, snapshot
//! refresh; NO cpal (the factory injects a MockSynth, mirroring prod wiring).

use std::sync::{Arc, Mutex, RwLock};

use rusty_audio::player::{Command, PlayerCore};
use rusty_audio::synth::{MockSynth, Synth};
use rusty_core::read_midi;
use rusty_ui::playback::{pump, PlaybackSnapshot, PumpInput};
use std::path::Path;

const RATE: u32 = 48_000;

fn fixture() -> rusty_core::MidiFile {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/fixtures/fmt0_ppq96.mid");
    read_midi(&p, false).expect("fixture parses")
}

fn player_with_midi(midi: rusty_core::MidiFile) -> Arc<Mutex<PlayerCore>> {
    Arc::new(Mutex::new(PlayerCore::new(
        Box::new(MockSynth::new()),
        midi,
        RATE,
        0,
    )))
}

#[test]
fn play_command_advances_snapshot() {
    let midi = fixture();
    let player = player_with_midi(fixture());
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot::default()));
    tx.send(Command::Play).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        midi: Some(&midi),
        rate: RATE,
        render_frames: 4800,
    });
    let snap = snapshot.read().unwrap();
    assert!(snap.playing);
    assert!(snap.cursor_seconds > 0.0);
    assert!(!snap.syllables.is_empty(), "syllables from the fixture lyrics");
}

#[test]
fn pause_freezes_and_seek_snaps() {
    let midi = fixture();
    let player = player_with_midi(fixture());
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot::default()));
    tx.send(Command::Play).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        midi: Some(&midi),
        rate: RATE,
        render_frames: 4800,
    });
    let t_before = snapshot.read().unwrap().cursor_seconds;
    tx.send(Command::Pause).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        midi: Some(&midi),
        rate: RATE,
        render_frames: 4800,
    });
    let t_after = snapshot.read().unwrap().cursor_seconds;
    assert!(!snapshot.read().unwrap().playing);
    tx.send(Command::SeekMs(1_500)).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        midi: Some(&midi),
        rate: RATE,
        render_frames: 4800,
    });
    let t_seeked = snapshot.read().unwrap().cursor_seconds;
    assert!((t_seeked - 1.5).abs() < 0.05, "seek snaps cursor: {t_seeked}");
    assert!(
        (t_after - t_before).abs() < 0.05,
        "paused cursor frozen: {t_before} vs {t_after}"
    );
}
