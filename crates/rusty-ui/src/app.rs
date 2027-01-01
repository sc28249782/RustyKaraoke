//! M4: application shell — config, song browser, selection, playback
//! controls, and the lyric canvas (Task 5 integration).

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use eframe::egui;
use rusty_audio::player::Command;
use rusty_core::config::Config;
use rusty_core::songdb::{SongDb, SongRow};
use crate::playback::PlaybackSnapshot;

/// Pure helper (unit-tested): case-insensitive substring filter on name+artist.
pub fn filter_songs(rows: &[SongRow], query: &str) -> Vec<usize> {
    let q = query.trim();
    if q.is_empty() {
        return (0..rows.len()).collect();
    }
    let ql = q.to_lowercase();
    rows.iter()
        .enumerate()
        .filter(|(_, r)| {
            r.name.to_lowercase().contains(&ql) || r.artist.to_lowercase().contains(&ql)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Pure (unit-tested): resolves a SongRow to its absolute .mid/.kar path.
/// NCN `path` = "/Song/B/x.mid" relative to the NCN root; KAR similar under
/// the KAR root.
pub fn song_mid_path(config: &Config, row: &SongRow) -> PathBuf {
    let rel = row.path.trim_start_matches('/');
    match row.songtype.as_str() {
        "NCN" => config.ncn_path.join(rel),
        _ => config.kar_path.join(rel),
    }
}

pub struct RustyApp {
    pub config: Config,
    pub db: Option<SongDb>,
    pub rows: Vec<SongRow>,
    pub filtered: Vec<usize>,
    pub query: String,
    pub selected: Option<usize>,
    pub status: String,
    /// Active playback (Task 5): command channel + shared snapshot.
    pub playback: Option<(std::sync::mpsc::Sender<Command>, Arc<RwLock<PlaybackSnapshot>>)>,
}

impl RustyApp {
    pub fn new(config: Config) -> RustyApp {
        let (db, rows, status) = match SongDb::open(&config.database_path) {
            Ok(db) => {
                let rows = db.rows();
                let n = rows.len();
                (Some(db), rows, format!("loaded {n} songs"))
            }
            Err(e) => (None, Vec::new(), format!("database: {e}")),
        };
        let mut app = RustyApp {
            config,
            db,
            rows,
            filtered: Vec::new(),
            query: String::new(),
            selected: None,
            status,
            playback: None,
        };
        app.refilter();
        app
    }

    pub fn refilter(&mut self) {
        self.filtered = filter_songs(&self.rows, &self.query);
    }

    /// Loads the selected song into the playback thread (Task 5).
    fn start_playback(&mut self, row_index: usize) {
        let row = &self.rows[row_index];
        let mid_path = song_mid_path(&self.config, row);
        if !mid_path.exists() {
            self.status = format!("missing file: {}", mid_path.display());
            return;
        }
        let midi = match rusty_core::read_midi(&mid_path, false) {
            Ok(m) => m,
            Err(e) => {
                self.status = format!("cannot parse {}: {e}", mid_path.display());
                return;
            }
        };
        // Lyrics/cursors: NCN → .LYR/.CUR (byte-exact M2 codecs); else embedded.
        let (lyrics, cursors) = if row.songtype == "NCN" {
            let base = self.config.ncn_path.clone();
            let lyr = rusty_core::ncn::get_lyr_file_path(&mid_path, &base)
                .and_then(|p| std::fs::read(p).ok());
            let cur = rusty_core::ncn::get_cur_file_path(&mid_path, &base)
                .and_then(|p| std::fs::read(p).ok());
            match (lyr, cur) {
                (Some(lb), Some(cb)) => (
                    rusty_core::ncn::read_lyrics(&lb),
                    rusty_core::ncn::read_cur_file(&cb, midi.resolution() as u32),
                ),
                _ => (midi.lyrics().to_string(), midi.lyrics_cursor().to_vec()),
            }
        } else {
            (midi.lyrics().to_string(), midi.lyrics_cursor().to_vec())
        };

        let title = row.name.clone();
        let sf_path = self.config.soundfont_path.to_string_lossy().into_owned();
        match crate::playback::spawn(
            midi,
            title.clone(),
            lyrics,
            cursors,
            Box::new(move |rate| {
                Ok(Box::new(rusty_audio::synth::RustySynthBackend::new(
                    std::path::Path::new(&sf_path),
                    rate,
                )?) as Box<dyn rusty_audio::synth::Synth>)
            }),
        ) {
            Ok((tx, snapshot)) => {
                tx.send(Command::Play).ok();
                self.playback = Some((tx, snapshot));
                self.status = format!("playing: {title}");
            }
            Err(e) => self.status = format!("playback: {e}"),
        }
    }
}

impl eframe::App for RustyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("RustyKaraoke");
            ui.horizontal(|ui| {
                ui.label("ค้นหา:");
                if ui.text_edit_singleline(&mut self.query).changed() {
                    self.refilter();
                }
                ui.label(&self.status);
            });
            ui.separator();
            let panel = egui::ScrollArea::vertical().show(ui, |ui| {
                let mut clicked: Option<usize> = None;
                for &i in &self.filtered {
                    let r = &self.rows[i];
                    let label = if r.artist.is_empty() {
                        r.name.clone()
                    } else {
                        format!("{} — {}", r.name, r.artist)
                    };
                    if ui.selectable_label(self.selected == Some(i), label).clicked() {
                        clicked = Some(i);
                    }
                }
                clicked
            });
            if let Some(i) = panel.inner {
                self.selected = Some(i);
                self.start_playback(i);
            }
            // Transport + lyric canvas while a song is loaded
            if let Some((tx, snapshot)) = &self.playback {
                ui.separator();
                let snap = snapshot.read().unwrap();
                let (playing, cur, total, bpm_speed, transpose) = (
                    snap.playing,
                    snap.cursor_seconds,
                    snap.total_seconds,
                    snap.bpm_speed,
                    snap.transpose,
                );
                drop(snap);
                ui.horizontal(|ui| {
                    if ui.button(if playing { "⏸ พัก" } else { "▶ เล่น" }).clicked() {
                        if playing {
                            tx.send(Command::Pause).ok();
                        } else {
                            tx.send(Command::Play).ok();
                        }
                    }
                    if ui.button("-5s").clicked() {
                        tx.send(Command::SeekMs(-5_000)).ok();
                    }
                    if ui.button("+5s").clicked() {
                        tx.send(Command::SeekMs(5_000)).ok();
                    }
                    if ui.button("bpm-").clicked() {
                        tx.send(Command::SetBpmSpeed(bpm_speed - 5)).ok();
                    }
                    if ui.button("bpm+").clicked() {
                        tx.send(Command::SetBpmSpeed(bpm_speed + 5)).ok();
                    }
                    if ui.button("ทรานสโพส -").clicked() {
                        tx.send(Command::SetTranspose(transpose - 1)).ok();
                    }
                    if ui.button("ทรานสโพส +").clicked() {
                        tx.send(Command::SetTranspose(transpose + 1)).ok();
                    }
                });
                ui.label(format!("{:.1} / {:.1} s · bpm{bpm_speed:+}", cur, total));
            }
        });
    }
}
