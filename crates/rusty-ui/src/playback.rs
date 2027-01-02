//! M4 Task 5: playback integration — ONE persistent thread + cpal stream for
//! the app lifetime; songs are swapped via `Command::LoadSong` (review I2).
//! The pump NEVER holds the PlayerCore lock while rendering (try_lock only),
//! so the audio callback is never starved.

use std::sync::{Arc, Mutex, RwLock};

use rusty_audio::player::{Command, LoadedSong, PlayerCore};
use rusty_audio::synth::Synth;
use rusty_core::karaoke::{lyric_lines, Syllable};
use rusty_core::MidiFile;

/// Synth factory: receives the picked output rate, returns a ready synth.
/// Shared (Arc) so LoadSong swaps can build synths on the pump thread.
pub type SynthFactory = Arc<dyn Fn(u32) -> Result<Box<dyn Synth>, String> + Send + Sync>;

/// UI-readable state, refreshed by the pump every cycle (~50 ms).
#[derive(Debug, Clone, Default)]
pub struct PlaybackSnapshot {
    pub playing: bool,
    pub cursor_seconds: f64,
    pub total_seconds: f64,
    pub title: String,
    pub bpm_speed: i32,
    pub transpose: i32,
    /// Flattened per-char syllables (rusty-core karaoke map) for LyricCanvas.
    pub syllables: Vec<Syllable>,
    /// bpm_speed the syllables were computed with (recompute on change — I3).
    pub syllables_bpm: i32,
    /// Raw lyric data kept for bpm recompute (review I3).
    pub lyrics: String,
    pub cursor_ticks: Vec<i64>,
    /// Parallel to `syllables`: [line index, char pos in line, chars in line].
    pub positions: Vec<[usize; 3]>,
    /// Display line texts (shaped by LyricCanvas).
    pub lines_text: Vec<String>,
    /// Audio-stream/factory failure surfaced to the UI (review I4).
    pub audio_error: Option<String>,
    /// Output rate the player runs at (for sample↔second math in the UI).
    pub rate: u32,
    /// Pipeline latency the UI clock must subtract: the cursor counts what
    /// has been RENDERED, but what you HEAR trails it by the ALSA ring
    /// buffer + the PulseAudio/RDP sink latency (owner report: lyric ran
    /// ahead of the audio). Measured on this machine (pactl sink-input
    /// introspection): ring = exactly the configured buffer, sink ≈ 190 ms.
    pub lead_seconds: f64,
}

pub struct PumpInput<'a> {
    pub player: &'a Arc<Mutex<PlayerCore>>,
    pub rx: &'a std::sync::mpsc::Receiver<Command>,
    pub snapshot: &'a RwLock<PlaybackSnapshot>,
    /// Test hook: frames to render on the PlayerCore directly (prod renders
    /// through the cpal callback; render_frames is 0 there).
    pub render_frames: usize,
    /// Synth factory for LoadSong swaps (prod: Some; headless tests may pass
    /// a MockSynth factory).
    pub factory: Option<&'a SynthFactory>,
}

/// Builds the syllable map + display rows from the snapshot's raw lyric data.
fn refresh_lyric_view(snap: &mut PlaybackSnapshot, midi: &MidiFile, rate: u32) {
    let lines = lyric_lines(&snap.lyrics, &snap.cursor_ticks, midi, rate, snap.syllables_bpm);
    let mut syllables = Vec::new();
    let mut positions = Vec::new();
    for (li, line) in lines.into_iter().enumerate() {
        let n = line.syllables.len();
        for (pi, s) in line.syllables.into_iter().enumerate() {
            syllables.push(s);
            positions.push([li, pi, n]);
        }
    }
    snap.syllables = syllables;
    snap.positions = positions;
    snap.lines_text = split_display_lines(&snap.lyrics);
}

/// Public seeding (mirrors spawn's initial view computation; used by tests).
pub fn seed_lyric_view(snap: &mut PlaybackSnapshot, midi: &MidiFile, rate: u32) {
    refresh_lyric_view(snap, midi, rate);
}

fn split_display_lines(lyrics: &str) -> Vec<String> {
    if lyrics.is_empty() {
        return vec![String::new(), String::new()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut chars = lyrics.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => lines.push(std::mem::take(&mut cur)),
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
    // Same empty-line→" " display fixup the syllable map applies.
    for l in lines.iter_mut() {
        if l.is_empty() {
            *l = " ".to_string();
        }
    }
    lines
}

/// Drains commands, optionally renders (tests), refreshes the snapshot.
/// One call = one pump cycle (prod loops it every ~50 ms).
/// Returns true when the channel is disconnected (thread must exit).
///
/// NOTE: the thread loop must NOT peek `rx` itself — a `try_recv()` alive
/// check consumed and silently discarded the queued `Play` command every
/// cycle (owner test: playing stayed false, cmds=0). Disconnect detection
/// lives here, after the full drain.
pub fn pump(input: PumpInput) -> bool {
    let mut bpm_dirty = false;
    let mut audio_error: Option<String> = None;
    let mut cmd_count = 0usize;
    if let Ok(mut player) = input.player.try_lock() {
        while let Ok(cmd) = input.rx.try_recv() {
            cmd_count += 1;
            match cmd {
                Command::LoadSong(ls) => {
                    let rate = player.sample_rate();
                    match input.factory.and_then(|f| f(rate).ok()) {
                        Some(synth) => {
                            player.swap_song(synth, ls.midi);
                            let mut snap = input.snapshot.write().unwrap();
                            snap.title = ls.title;
                            snap.lyrics = ls.lyrics;
                            snap.cursor_ticks = ls.cursor_ticks;
                            snap.syllables_bpm = player.bpm_speed();
                            bpm_dirty = true;
                        }
                        None => {
                            audio_error =
                                Some("cannot build synth for the new song".into());
                        }
                    }
                }
                other => player.apply(&other),
            }
        }
        if input.render_frames > 0 {
            let mut l = vec![0.0f32; input.render_frames];
            let mut r = vec![0.0f32; input.render_frames];
            player.render_block(&mut l, &mut r);
        }
        let mut snap = input.snapshot.write().unwrap();
        if std::env::var("RUSTYKARAOKE_TRACE").is_ok() {
            eprintln!(
                "[trace] pump: playing={} cursor={:.2} total={:.2} cmds={cmd_count}",
                player.is_playing(),
                player.cursor_seconds(),
                player.total_seconds()
            );
        }
        snap.playing = player.is_playing();
        // UI clock = render cursor minus the pipeline lead (what is queued in
        // the ALSA ring + the PA/RDP sink). A song that has ended shows the
        // exact total instead of total−lead.
        snap.cursor_seconds = if player.finished() {
            player.total_seconds()
        } else {
            (player.cursor_seconds() - snap.lead_seconds).max(0.0)
        };
        snap.total_seconds = player.total_seconds();
        snap.bpm_speed = player.bpm_speed();
        snap.transpose = player.transpose();
        snap.rate = player.sample_rate();
        if snap.syllables_bpm != player.bpm_speed() {
            snap.syllables_bpm = player.bpm_speed();
            bpm_dirty = true;
        }
        if let Some(e) = audio_error {
            snap.audio_error = Some(e);
        }
    } else if std::env::var("RUSTYKARAOKE_TRACE").is_ok() {
        eprintln!("[trace] pump: try_lock FAILED (callback holds the mutex?)");
    }
    // Disconnect check AFTER the full drain: Empty = alive, Disconnected = exit.
    let disconnected = matches!(
        input.rx.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Disconnected)
    );
    if bpm_dirty {
        // Re-lock separately: recompute needs the (possibly swapped) MidiFile.
        if let Ok(player) = input.player.try_lock() {
            if !input.snapshot.read().unwrap().lyrics.is_empty() {
                let rate = player.sample_rate();
                let midi = player.midi_ref().clone();
                drop(player);
                let mut snap = input.snapshot.write().unwrap();
                refresh_lyric_view(&mut snap, &midi, rate);
            }
        }
        let _ = bpm_dirty;
    }
    disconnected
}

/// Prod wiring: builds the synth via `factory(rate)` from M3's `pick_output()`,
/// starts the cpal stream immediately (paused = silence), and spawns ONE
/// persistent pump thread. Songs are swapped with `Command::LoadSong`; the
/// thread exits only when the command sender is dropped (app shutdown).
pub fn spawn(
    first: LoadedSong,
    factory: SynthFactory,
) -> Result<(std::sync::mpsc::Sender<Command>, Arc<RwLock<PlaybackSnapshot>>), String> {
    eprintln!("[trace] spawn enter");
    let (device, cfg, rate) = rusty_audio::player::pick_output()?;
    // Clock lead = our ALSA ring (the Fixed buffer) + the PA/RDP sink latency
    // (measured ≈190 ms via pactl; RUSTYKARAOKE_SINK_LATENCY_MS overrides).
    let ring = rusty_audio::player::ring_ms(&cfg, rate);
    let sink_ms: f64 = std::env::var("RUSTYKARAOKE_SINK_LATENCY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(190.0);
    let lead_seconds = (ring + sink_ms) / 1000.0;
    eprintln!("[trace] picked rate={rate} lead={lead_seconds:.3}s");
    eprintln!("[trace] building synth (SF2 load)");
    let synth = factory(rate)?;
    eprintln!("[trace] synth built");
    let lyrics = first.lyrics.clone();
    let cursor_ticks = first.cursor_ticks.clone();
    let title = first.title.clone();
    let mut snapshot = PlaybackSnapshot {
        playing: false,
        cursor_seconds: 0.0,
        total_seconds: 0.0,
        title,
        bpm_speed: 0,
        transpose: 0,
        syllables: Vec::new(),
        syllables_bpm: 0,
        lyrics,
        cursor_ticks,
        positions: Vec::new(),
        lines_text: Vec::new(),
        audio_error: None,
        rate,
        lead_seconds,
    };
    refresh_lyric_view(&mut snapshot, &first.midi, rate);
    eprintln!("[trace] player core built, syllables={}", snapshot.syllables.len());
    let player = Arc::new(Mutex::new(PlayerCore::new(synth, first.midi, rate, 0)));
    let snapshot = Arc::new(RwLock::new(snapshot));
    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let snap_handle = snapshot.clone();
    let player_handle = player.clone();
    std::thread::spawn(move || {
        // cpal::Stream is !Send — created and kept on this thread. The stream
        // MUST be bound OUTSIDE the match and held for the whole loop:
        // `Ok(_stream) => {}` drops it at the arm's end and the audio dies
        // instantly (this was the "no sound" bug).
        let _stream_keepalive =
            match rusty_audio::player::run_cpal_with_config(player_handle.clone(), device, cfg) {
                Ok(s) => Some(s),
                Err(e) => {
                    if let Ok(mut snap) = snap_handle.write() {
                        snap.audio_error = Some(format!("audio stream: {e}"));
                    }
                    None
                }
            };
        loop {
            // Exit ONLY when the sender is dropped (app shutdown); songs are
            // swapped via LoadSong, never by dropping the channel (review I2).
            // The disconnect check lives INSIDE pump() — an outer try_recv()
            // here consumed and discarded the queued Play command every cycle.
            if pump(PumpInput {
                player: &player_handle,
                rx: &rx,
                snapshot: &snap_handle,
                render_frames: 0,
                factory: Some(&factory),
            }) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    Ok((tx, snapshot))
}
