//! M4 Task 5: playback integration — a pump thread owning the command
//! channel + snapshot refresh. The audio thread renders via M3's cpal wiring;
//! the pump NEVER holds the PlayerCore lock while rendering (try_lock only),
//! so the audio callback is never starved.

use std::sync::{Arc, Mutex, RwLock};

use rusty_audio::player::{Command, PlayerCore};
use rusty_audio::synth::Synth;
use rusty_core::karaoke::{lyric_lines, Syllable};
use rusty_core::MidiFile;

#[derive(Debug, Clone, Default)]
pub struct PlaybackSnapshot {
    pub playing: bool,
    pub cursor_seconds: f64,
    pub total_seconds: f64,
    pub title: String,
    /// Current bpm_speed (for UI ± buttons; player exposes it).
    pub bpm_speed: i32,
    /// Current transpose (for UI ± buttons; player exposes it).
    pub transpose: i32,
    /// Flattened per-char syllables (rusty-core karaoke map) for LyricCanvas.
    pub syllables: Vec<Syllable>,
}

/// Synth factory: receives the picked output rate, returns a ready synth.
pub type SynthFactory =
    Box<dyn FnOnce(u32) -> Result<Box<dyn Synth>, String> + Send>;

pub struct PumpInput<'a> {
    pub player: &'a Arc<Mutex<PlayerCore>>,
    pub rx: &'a std::sync::mpsc::Receiver<Command>,
    pub snapshot: &'a RwLock<PlaybackSnapshot>,
    /// Present → syllables are loaded into the snapshot once (empty → filled).
    pub midi: Option<&'a MidiFile>,
    /// Sample rate for the karaoke map (pump has no device access in tests).
    pub rate: u32,
    /// Test hook: frames to render on the PlayerCore directly (prod renders
    /// through the cpal callback; render_frames is 0 there).
    pub render_frames: usize,
}

/// Drains commands, optionally renders (tests), refreshes the snapshot.
/// One call = one pump cycle (prod loops it every ~50 ms).
pub fn pump(input: PumpInput) {
    if let Some(midi) = input.midi {
        let mut snap = input.snapshot.write().unwrap();
        if snap.syllables.is_empty() {
            snap.syllables = lyric_lines(midi.lyrics(), midi.lyrics_cursor(), midi, input.rate, 0)
                .into_iter()
                .flat_map(|l| l.syllables)
                .collect();
        }
    }
    if let Ok(mut player) = input.player.try_lock() {
        while let Ok(cmd) = input.rx.try_recv() {
            player.apply(&cmd);
        }
        if input.render_frames > 0 {
            let mut l = vec![0.0f32; input.render_frames];
            let mut r = vec![0.0f32; input.render_frames];
            player.render_block(&mut l, &mut r);
        }
        let mut snap = input.snapshot.write().unwrap();
        snap.playing = player.is_playing();
        snap.cursor_seconds = player.cursor_seconds();
        snap.total_seconds = player.total_seconds();
        snap.bpm_speed = player.bpm_speed();
        snap.transpose = player.transpose();
    }
}

/// Prod wiring: builds the synth via `synth_factory(rate)` from M3's
/// `pick_output()`, starts the cpal stream immediately (paused = silence),
/// and spawns the pump thread. The stream lives on the thread until the
/// process exits (Stream drop hangs on WSLg teardown — M3 ruling).
pub fn spawn(
    midi: MidiFile,
    title: String,
    lyrics: String,
    cursor_ticks: Vec<i64>,
    synth_factory: SynthFactory,
) -> Result<(std::sync::mpsc::Sender<Command>, Arc<RwLock<PlaybackSnapshot>>), String> {
    let (device, cfg, rate) = rusty_audio::player::pick_output()?;
    let synth = synth_factory(rate)?;
    // Syllables at the REAL output rate (karaoke map is pure; cheap once).
    let syllables = lyric_lines(&lyrics, &cursor_ticks, &midi, rate, 0)
        .into_iter()
        .flat_map(|l| l.syllables)
        .collect();
    let player = Arc::new(Mutex::new(PlayerCore::new(synth, midi, rate, 0)));
    let snapshot = Arc::new(RwLock::new(PlaybackSnapshot {
        playing: false,
        cursor_seconds: 0.0,
        total_seconds: 0.0,
        title,
        bpm_speed: 0,
        transpose: 0,
        syllables,
    }));
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snap_handle = snapshot.clone();
    let player_handle = player.clone();
    std::thread::spawn(move || {
        // cpal::Stream is !Send — it must be created and kept on this thread.
        // (Creating it after PlayerCore is fine: the callback finds the same
        // Arc<Mutex<PlayerCore>>; paused → render_block outputs silence.)
        match rusty_audio::player::run_cpal_with_config(player_handle.clone(), device, cfg) {
            Ok(_stream) => {} // held by the loop below for the process lifetime
            Err(e) => eprintln!("audio stream: {e} (playback will be silent)"),
        }
        loop {
            pump(PumpInput {
                player: &player_handle,
                rx: &rx,
                snapshot: &snap_handle,
                midi: None, // syllables pre-computed in the snapshot
                rate,
                render_frames: 0,
            });
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    Ok((tx, snapshot))
}
