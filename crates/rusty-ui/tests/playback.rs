//! M4 Task 5: the playback pump — command channel → PlayerCore, snapshot
//! refresh; NO cpal (the factory injects a MockSynth, mirroring prod wiring).
//! Covers review I2 (LoadSong swap keeps the thread), I3 (bpm recompute).

use std::sync::{Arc, Mutex, RwLock};

use rusty_audio::player::{Command, LoadedSong, PlayerCore};
use rusty_audio::synth::{MockSynth, Synth};
use rusty_core::read_midi;
use rusty_ui::playback::{pump, seed_lyric_view, PlaybackSnapshot, PumpInput, SynthFactory};
use std::path::Path;

const RATE: u32 = 48_000;

fn fixture() -> rusty_core::MidiFile {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/fixtures/fmt0_ppq96.mid");
    read_midi(&p, false).expect("fixture parses")
}

fn mock_factory() -> SynthFactory {
    Arc::new(|_rate| Ok(Box::new(MockSynth::new()) as Box<dyn Synth>))
}

fn player_with(midi: rusty_core::MidiFile) -> Arc<Mutex<PlayerCore>> {
    Arc::new(Mutex::new(PlayerCore::new(
        Box::new(MockSynth::new()),
        midi,
        RATE,
        0,
    )))
}

fn loaded(midi: rusty_core::MidiFile) -> LoadedSong {
    LoadedSong {
        midi,
        title: "เพลงทดสอบ".into(),
        lyrics: "กขค".into(),
        cursor_ticks: vec![480, 960, 1440],
    }
}

#[test]
fn play_command_advances_snapshot_and_fills_lyric_view() {
    let midi = fixture();
    let player = player_with(midi.clone());
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot::default()));
    // Seed the raw lyric data the way spawn does.
    {
        let mut snap = snapshot.write().unwrap();
        snap.lyrics = "กขค".into();
        snap.cursor_ticks = vec![480, 960, 1440];
        snap.syllables_bpm = 0;
    }
    seed_lyric_view(&mut snapshot.write().unwrap(), &midi, RATE);
    tx.send(Command::Play).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        render_frames: 4800,
        factory: Some(&mock_factory()),
    });
    let snap = snapshot.read().unwrap();
    assert!(snap.playing);
    assert!(snap.cursor_seconds > 0.0);
    assert_eq!(snap.syllables.len(), 3, "3 chars → 3 syllables");
    assert_eq!(snap.positions[0], [0, 0, 3]);
    assert!(!snap.lines_text.is_empty());
}

#[test]
fn pause_freezes_and_seek_snaps() {
    let midi = fixture();
    let player = player_with(midi.clone());
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot::default()));
    tx.send(Command::Play).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        render_frames: 4800,
        factory: Some(&mock_factory()),
    });
    let t_before = snapshot.read().unwrap().cursor_seconds;
    tx.send(Command::Pause).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        render_frames: 4800,
        factory: Some(&mock_factory()),
    });
    let t_after = snapshot.read().unwrap().cursor_seconds;
    assert!(!snapshot.read().unwrap().playing);
    tx.send(Command::SeekMs(1_500)).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        render_frames: 4800,
        factory: Some(&mock_factory()),
    });
    let t_seeked = snapshot.read().unwrap().cursor_seconds;
    assert!((t_seeked - 1.5).abs() < 0.05, "seek snaps cursor: {t_seeked}");
    assert!(
        (t_after - t_before).abs() < 0.05,
        "paused cursor frozen: {t_before} vs {t_after}"
    );
}

#[test]
fn bpm_change_recomputes_syllables() {
    // Review I3: SetBpmSpeed rebuilds tick→sample; the syllable map must be
    // recomputed or the highlight desyncs.
    let midi = fixture();
    let player = player_with(midi.clone());
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot::default()));
    {
        let mut snap = snapshot.write().unwrap();
        snap.lyrics = "กขค".into();
        snap.cursor_ticks = vec![480, 960, 1440];
        snap.syllables_bpm = 0;
    }
    tx.send(Command::SetBpmSpeed(60)).unwrap(); // 120+60=180 bpm
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        render_frames: 4800,
        factory: Some(&mock_factory()),
    });
    let snap = snapshot.read().unwrap();
    assert_eq!(snap.syllables_bpm, 60, "map recomputed for the new speed");
    assert!(!snap.syllables.is_empty());
    // tick 480 @180 bpm = 480/96 beats * (1/3 s) = 1.6667 s → 80 000 samples
    assert_eq!(snap.syllables[0].start_sample, 80_000);
}

#[test]
fn load_song_swaps_player_without_new_thread() {
    // Review I2: switching songs goes through LoadSong on the SAME player.
    let midi = fixture();
    let player = player_with(midi);
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot::default()));
    let second = loaded(fixture());
    tx.send(Command::LoadSong(Box::new(second))).unwrap();
    tx.send(Command::Play).unwrap();
    pump(PumpInput {
        player: &player,
        rx: &rx,
        snapshot: &snapshot,
        render_frames: 4800,
        factory: Some(&mock_factory()),
    });
    let snap = snapshot.read().unwrap();
    assert_eq!(snap.title, "เพลงทดสอบ");
    assert!(snap.playing);
    assert_eq!(snap.syllables.len(), 3, "syllables from LoadSong's lyrics");
    assert!(snap.cursor_seconds > 0.0, "new song plays on the same core");
}
