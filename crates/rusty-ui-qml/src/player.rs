//! M5: playback controller singleton (qtbridge) over rusty-audio's
//! persistent audio thread (`rusty_ui::playback::spawn`, review I2 reuse).
//!
//! State flows to QML through a 50 ms Timer calling `poll()`, which reads
//! the pump's snapshot and updates qproperties (QML Timer slot runs in the
//! GUI thread where the Rc-backed QObject lives — the audio thread never
//! touches Qt objects).

use std::sync::{Arc, RwLock};

// Attribute macros are applied to this file's `impl`, so they must be in
// file scope; qproperty! is a macro_rules! invocation (also needs import).
use qtbridge::qobject;
use rusty_audio::player::{Command, LoadedSong};
use rusty_core::songdb::{SongDb, SongRow};
use rusty_core::karaoke;

type PlaybackHandle = (
    std::sync::mpsc::Sender<Command>,
    Arc<RwLock<rusty_ui::playback::PlaybackSnapshot>>,
);

#[derive(Default)]
pub struct Player {
    config: Option<rusty_core::Config>,
    db: Option<SongDb>,
    playback: Option<PlaybackHandle>,
    status: String,
    // qproperty mirrors
    playing: bool,
    position_sec: f64,
    total_sec: f64,
    bpm_speed: i32,
    transpose: i32,
    line1: String,
    line1_sweep: f64,
    line2: String,
}

#[qobject(Singleton)]
impl Player {
    #[qslot]
    pub fn init(&mut self, config_path: String) {
        match rusty_core::Config::load(std::path::Path::new(&config_path)) {
            Ok(cfg) => {
                let db_path = cfg.database_path.clone();
                match SongDb::open(std::path::Path::new(&db_path)) {
                    Ok(db) => self.db = Some(db),
                    Err(e) => {
                        self.status = format!("cannot open db {}: {e}", db_path.display())
                    }
                }
                self.config = Some(cfg);
                self.status = "ready".into();
            }
            Err(e) => self.status = format!("config error: {e}"),
        }
        self.status_changed();
    }

    #[qslot]
    pub fn play_row(&mut self, db_row: i32) {
        // Clone the needed data first so `self` is free for start_song's
        // mutable borrows (slots take &mut self).
        let (config, row) = {
            let Some(config) = self.config.as_ref().cloned() else {
                return;
            };
            let Some(db) = &self.db else {
                return;
            };
            let rows = db.rows();
            let Some(row) = rows.get(db_row.max(0) as usize) else {
                return;
            };
            (config, row.clone())
        };
        self.start_song(&config, &row);
    }

    fn start_song(&mut self, config: &rusty_core::Config, row: &SongRow) {
        let mid_path = rusty_ui::app::song_mid_path(config, row);
        if !mid_path.exists() {
            self.status = format!("missing file: {}", mid_path.display());
            self.status_changed();
            return;
        }
        let midi = match rusty_core::read_midi(&mid_path, false) {
            Ok(m) => m,
            Err(e) => {
                self.status = format!("cannot parse {}: {e}", mid_path.display());
                self.status_changed();
                return;
            }
        };
        let (lyrics, cursor_ticks) = match collect_lyric_data(config, row, &mid_path, &midi) {
            Ok(x) => x,
            Err(e) => {
                self.status = e;
                self.status_changed();
                return;
            }
        };
        let title = row.name.clone();
        let sf_path = config.soundfont_path.to_string_lossy().into_owned();
        if sf_path.is_empty() {
            self.status = "no soundfont configured".into();
            self.status_changed();
            return;
        }
        let sf = sf_path.clone();
        let factory: rusty_ui::playback::SynthFactory = Arc::new(move |rate| {
            Ok(Box::new(rusty_audio::synth::RustySynthBackend::new(
                std::path::Path::new(&sf),
                rate,
            )?) as Box<dyn rusty_audio::synth::Synth>)
        });
        match &self.playback {
            Some((tx, _)) => {
                tx.send(Command::LoadSong(Box::new(LoadedSong {
                    midi,
                    title,
                    lyrics,
                    cursor_ticks,
                })))
                .ok();
                tx.send(Command::Play).ok();
            }
            None => {
                match rusty_ui::playback::spawn(
                    LoadedSong {
                        midi,
                        title,
                        lyrics,
                        cursor_ticks,
                    },
                    factory,
                ) {
                    Ok((tx, snapshot)) => {
                        tx.send(Command::Play).ok();
                        self.playback = Some((tx, snapshot));
                    }
                    Err(e) => {
                        self.status = format!("audio error: {e}");
                        self.status_changed();
                        return;
                    }
                }
            }
        }
        self.status = format!("playing: {}", row.name);
        self.status_changed();
    }

    #[qslot]
    pub fn pause_resume(&mut self) {
        if let Some((tx, _)) = &self.playback {
            if self.playing {
                tx.send(Command::Pause).ok();
            } else {
                tx.send(Command::Play).ok();
            }
        }
    }

    #[qslot]
    pub fn seek_seconds(&mut self, seconds: f64) {
        if let Some((tx, _)) = &self.playback {
            tx.send(Command::SeekMs((seconds * 1000.0) as i64)).ok();
        }
    }

    /// Slot names must not clash with the `bpmSpeed`/`transpose` qproperties.
    #[qslot]
    pub fn bpm_by(&mut self, delta: i32) {
        if let Some((tx, _)) = &self.playback {
            tx.send(Command::SetBpmSpeed(self.bpm_speed + delta)).ok();
        }
    }

    #[qslot]
    pub fn transpose_by(&mut self, delta: i32) {
        if let Some((tx, _)) = &self.playback {
            tx.send(Command::SetTranspose(self.transpose + delta)).ok();
        }
    }

    #[qslot]
    pub fn stop(&mut self) {
        if let Some((tx, _)) = &self.playback {
            tx.send(Command::Pause).ok();
            tx.send(Command::SeekMs(0)).ok();
        }
        self.playing = false;
        self.playing_changed();
    }

    /// qslot — called by the QML Timer every ~50 ms. Reads the pump snapshot
    /// and refreshes every qproperty (playing, position, lyric lines, sweep).
    #[qslot]
    pub fn poll(&mut self) {
        let Some((_, snapshot)) = &self.playback else {
            return;
        };
        // Clone the Arc so the self borrow ends before the property updates.
        let snapshot = snapshot.clone();
        let snap = snapshot.read().unwrap();
        if self.playing != snap.playing {
            self.playing = snap.playing;
            self.playing_changed();
        }
        if self.position_sec != snap.cursor_seconds {
            self.position_sec = snap.cursor_seconds;
            self.position_sec_changed();
        }
        if self.total_sec != snap.total_seconds {
            self.total_sec = snap.total_seconds;
            self.total_sec_changed();
        }
        if self.bpm_speed != snap.bpm_speed {
            self.bpm_speed = snap.bpm_speed;
            self.bpm_speed_changed();
        }
        if self.transpose != snap.transpose {
            self.transpose = snap.transpose;
            self.transpose_changed();
        }
        // Lyric view: the active line (base text + sweep fraction) and the
        // next line, straight from the M4 karaoke map.
        let rate = snap.rate;
        let cursor_sample = (snap.cursor_seconds * rate as f64).round() as u64;
        let borrowed: Vec<&karaoke::Syllable> = snap.syllables.iter().collect();
        let (new_line1, new_line2, new_sweep) = match karaoke::active_syllable(&borrowed, cursor_sample) {
            Some(i) => {
                let [li, _pi, _n] = snap.positions[i];
                let frac = karaoke::highlight(&borrowed, i, cursor_sample);
                let line1 = snap.lines_text.get(li).cloned().unwrap_or_default();
                let line2 = snap
                    .lines_text
                    .get(li + 1)
                    .cloned()
                    .unwrap_or_default();
                (line1, line2, frac as f64)
            }
            None => {
                let next = snap
                    .syllables
                    .iter()
                    .position(|s| s.start_sample > cursor_sample)
                    .map(|i| snap.positions[i][0]);
                match next {
                    Some(li) => (
                        String::new(),
                        snap.lines_text.get(li).cloned().unwrap_or_default(),
                        0.0,
                    ),
                    None => (String::new(), String::new(), 0.0),
                }
            }
        };
        drop(snap);
        if self.line1 != new_line1 {
            self.line1 = new_line1;
            self.line1_changed();
        }
        if self.line2 != new_line2 {
            self.line2 = new_line2;
            self.line2_changed();
        }
        let s = new_sweep;
        if self.line1_sweep != s {
            self.line1_sweep = s;
            self.line1_sweep_changed();
        }
    }

    qproperty!("playing", Member = playing, Notify = playing_changed);
    #[qsignal]
    fn playing_changed(&mut self){}

    qproperty!("positionSec", Member = position_sec, Notify = position_sec_changed);
    #[qsignal]
    fn position_sec_changed(&mut self){}

    qproperty!("totalSec", Member = total_sec, Notify = total_sec_changed);
    #[qsignal]
    fn total_sec_changed(&mut self){}

    qproperty!("bpmSpeed", Member = bpm_speed, Notify = bpm_speed_changed);
    #[qsignal]
    fn bpm_speed_changed(&mut self){}

    qproperty!("transpose", Member = transpose, Notify = transpose_changed);
    #[qsignal]
    fn transpose_changed(&mut self){}

    qproperty!("line1", Member = line1, Notify = line1_changed);
    #[qsignal]
    fn line1_changed(&mut self){}

    qproperty!("line1Sweep", Member = line1_sweep, Notify = line1_sweep_changed);
    #[qsignal]
    fn line1_sweep_changed(&mut self){}

    qproperty!("line2", Member = line2, Notify = line2_changed);
    #[qsignal]
    fn line2_changed(&mut self){}

    qproperty!("status", Member = status, Notify = status_changed);
    #[qsignal]
    fn status_changed(&mut self){}
}

/// NCN `.lyr`/`.cur` collection — mirrors rusty-ui app.rs (M4 start_playback).
fn collect_lyric_data(
    config: &rusty_core::Config,
    row: &SongRow,
    mid_path: &std::path::Path,
    midi: &rusty_core::MidiFile,
) -> Result<(String, Vec<i64>), String> {
    if row.songtype != "NCN" {
        return Ok((midi.lyrics().to_string(), midi.lyrics_cursor().to_vec()));
    }
    let base = config.ncn_path.clone();
    let lyr = rusty_core::ncn::get_lyr_file_path(mid_path, &base);
    let cur = rusty_core::ncn::get_cur_file_path(mid_path, &base);
    let (Some(lyr), Some(cur)) = (lyr, cur) else {
        return Err(format!("missing NCN sidecar files for {}", mid_path.display()));
    };
    let lb = std::fs::read(lyr).map_err(|e| e.to_string())?;
    let cb = std::fs::read(cur).map_err(|e| e.to_string())?;
    Ok((
        rusty_core::ncn::read_lyrics(&lb),
        rusty_core::ncn::read_cur_file(&cb, midi.resolution() as u32),
    ))
}
