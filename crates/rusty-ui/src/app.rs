//! M4: application shell — config, song browser, selection, playback
//! controls, and the lyric canvas (Task 5 integration).

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use eframe::egui;
use rusty_audio::player::{Command, LoadedSong};
use rusty_core::config::Config;
use rusty_core::songdb::{SongDb, SongRow};
use crate::lyric_canvas::{LyricCanvas, LyricView};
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
    /// Persistent playback (Task 5): ONE thread/stream for the app lifetime;
    /// songs swap via Command::LoadSong (review I2).
    pub playback: Option<(
        std::sync::mpsc::Sender<Command>,
        Arc<RwLock<PlaybackSnapshot>>,
    )>,
    /// Lyric canvas render state (fonts/shaping cached).
    pub canvas: LyricCanvas,
    /// The row currently loaded in the player (re-click guard, review M4).
    pub playing_row: Option<usize>,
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
            canvas: LyricCanvas::new(),
            playing_row: None,
        };
        app.refilter();
        app
    }

    pub fn refilter(&mut self) {
        self.filtered = filter_songs(&self.rows, &self.query);
    }

    /// Gathers a SongRow's lyrics/cursors the way the original did
    /// (NCN → .LYR/.CUR pair REQUIRED, review M3; KAR → embedded MIDI lyrics).
    /// Err(reason) on unusable data — never panics.
    fn collect_lyric_data(
        &self,
        row: &SongRow,
        mid_path: &std::path::Path,
        midi: &rusty_core::MidiFile,
    ) -> Result<(String, Vec<i64>), String> {
        if row.songtype != "NCN" {
            return Ok((midi.lyrics().to_string(), midi.lyrics_cursor().to_vec()));
        }
        let base = self.config.ncn_path.clone();
        let lyr = rusty_core::ncn::get_lyr_file_path(mid_path, &base);
        let cur = rusty_core::ncn::get_cur_file_path(mid_path, &base);
        if lyr.is_none() || cur.is_none() {
            let what = match (lyr.is_none(), cur.is_none()) {
                (true, true) => "Lyrics and Cursor",
                (true, false) => "Lyrics",
                (false, true) => "Cursor",
                (false, false) => unreachable!("guarded above"),
            };
            return Err(format!("missing {what} files for {}", mid_path.display()));
        }
        let lb = std::fs::read(lyr.unwrap()).map_err(|e| e.to_string())?;
        let cb = std::fs::read(cur.unwrap()).map_err(|e| e.to_string())?;
        Ok((
            rusty_core::ncn::read_lyrics(&lb),
            rusty_core::ncn::read_cur_file(&cb, midi.resolution() as u32),
        ))
    }

    /// Starts or switches the playback (review I2/M4 semantics).
    fn start_playback(&mut self, row_index: usize) {
        eprintln!("[trace] start_playback row={row_index}");
        if self.playing_row == Some(row_index) {
            eprintln!("[trace] re-click guard hit");
            return; // re-clicking the active row must not restart (review M4)
        }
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
        let (lyrics, cursor_ticks) = match self.collect_lyric_data(row, &mid_path, &midi) {
            Ok(x) => x,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let title = row.name.clone();

        let sf_path = self.config.soundfont_path.to_string_lossy().into_owned();
        if sf_path.is_empty() {
            self.status = "no soundfont configured".into();
            return;
        }
        let factory: crate::playback::SynthFactory = Arc::new(move |rate| {
            Ok(Box::new(rusty_audio::synth::RustySynthBackend::new(
                std::path::Path::new(&sf_path),
                rate,
            )?) as Box<dyn rusty_audio::synth::Synth>)
        });

        eprintln!("[trace] collected lyrics={} chars cursors={}", lyrics.chars().count(), cursor_ticks.len());
        match &self.playback {
            Some((tx, _)) => {
                eprintln!("[trace] LoadSong path");
                // Persistent thread: swap the song, keep the stream (review I2).
                tx.send(Command::LoadSong(Box::new(LoadedSong {
                    midi,
                    title: title.clone(),
                    lyrics,
                    cursor_ticks,
                })))
                .ok();
                tx.send(Command::Play).ok();
                self.playing_row = Some(row_index);
                self.status = format!("playing: {title}");
            }
            None => {
                eprintln!("[trace] spawn path");
                match crate::playback::spawn(
                    LoadedSong {
                        midi,
                        title: title.clone(),
                        lyrics,
                        cursor_ticks,
                    },
                    factory,
                ) {
                    Ok((tx, snapshot)) => {
                        tx.send(Command::Play).ok();
                        self.playback = Some((tx, snapshot));
                        self.playing_row = Some(row_index);
                        self.status = format!("playing: {title}");
                    }
                    Err(e) => self.status = format!("playback: {e}"),
                }
            }
        }
    }
}

impl eframe::App for RustyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("RustyKaraoke");
            ui.horizontal(|ui| {
                ui.label("ค้นหา:");
                let resp = ui.text_edit_singleline(&mut self.query);
                if resp.changed() {
                    self.refilter();
                }
                ui.label(&self.status);
                resp
            });
            // Keyboard navigation from the search box (works headlessly too):
            // ArrowDown/Up cycles the selection through filtered rows; Enter
            // starts the selected song (if not already playing it). NOTE:
            // singleline TextEdit does NOT lose focus on Enter in egui 0.38 —
            // requiring lost_focus here silently blocked starting (found by
            // owner test); key_pressed alone sees the event (like ArrowDown).
            let enter_in_search = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let nav = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::ArrowUp),
                )
            });
            if (nav.0 || nav.1) && !self.filtered.is_empty() {
                let cur = self.selected;
                let pos = cur
                    .and_then(|c| self.filtered.iter().position(|&f| f == c))
                    .unwrap_or(0);
                let new_pos = if nav.0 {
                    (pos + 1).min(self.filtered.len() - 1)
                } else {
                    pos.saturating_sub(1)
                };
                self.selected = Some(self.filtered[new_pos]);
            }
            if enter_in_search {
                if let Some(s) = self.selected {
                    if self.playing_row != Some(s) {
                        self.start_playback(s);
                    }
                }
            }
            ui.separator();

            // Transport controls at the TOP (owner feedback: they were pushed
            // below the 95k list and never seen).
            if let Some((tx, snapshot)) = &self.playback {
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
                    if ui.button("ปิดเพลง").clicked() {
                        tx.send(Command::Pause).ok();
                        tx.send(Command::SeekMs(0)).ok();
                        self.playing_row = None;
                    }
                    ui.label(format!("{:.1} / {:.1} s · bpm{bpm_speed:+}", cur, total));
                });
                ui.separator();
            }

            // Lyric canvas — always visible; empty when nothing loaded
            // (Review Focus 4: empty/instrumental must not panic).
            let canvas_rect = ui.available_rect_before_wrap();
            let canvas_rect = egui::Rect::from_min_size(
                canvas_rect.min,
                egui::vec2(canvas_rect.width(), canvas_rect.height() * 0.45),
            );
            {
                // Clone the Arc out first so `snap` never borrows through
                // `self` while `self.canvas` is mutably borrowed.
                let snapshot = self.playback.as_ref().map(|(_, s)| s.clone());
                if let Some(snapshot) = snapshot {
                    let snap = snapshot.read().unwrap();
                    // Surface audio errors in the status line (review I4).
                    if let Some(e) = &snap.audio_error {
                        self.status = format!("audio error: {e}");
                    }
                    let view = LyricView {
                        lines_text: &snap.lines_text,
                        positions: &snap.positions,
                        syllables: &snap.syllables,
                        cursor_seconds: snap.cursor_seconds,
                        rate: snap.rate,
                    };
                    let painter = ui.painter_at(canvas_rect);
                    self.canvas.draw(&painter, canvas_rect, &view);
                }
            }
            ui.allocate_rect(canvas_rect, egui::Sense::hover());

            // Incremental search over 95k+ songs: only render the first
            // MAX_VISIBLE_ROWS matches — never list the whole DB (owner
            // feedback: list should be search-driven, not a full dump).
            const MAX_VISIBLE_ROWS: usize = 150;
            if !self.query.trim().is_empty() || self.filtered.len() > MAX_VISIBLE_ROWS {
                ui.label(format!(
                    "พบ {} เพลง{} — พิมพ์ค้นหาเพิ่มเพื่อกรอง",
                    self.filtered.len(),
                    if self.filtered.len() > MAX_VISIBLE_ROWS {
                        format!(" (แสดง {MAX_VISIBLE_ROWS} แถวแรก)")
                    } else {
                        String::new()
                    }
                ));
            }
            let panel = egui::ScrollArea::vertical().show(ui, |ui| {
                let mut clicked: Option<usize> = None;
                for &i in self.filtered.iter().take(MAX_VISIBLE_ROWS) {
                    let r = &self.rows[i];
                    let label = if r.artist.is_empty() {
                        r.name.clone()
                    } else {
                        format!("{} — {}", r.name, r.artist)
                    };
                    let resp = ui.selectable_label(self.selected == Some(i), label);
                    // คลิกเดียว = เลือก + เล่นทันที (UX คาราโอเกะ; double-click
                    // บน list ที่ scroll อัตโนมัติ flaky — owner feedback)
                    // re-click guard อยู่ใน start_playback (playing_row)
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
                clicked
            });
            if let Some(i) = panel.inner {
                self.selected = Some(i);
                self.start_playback(i);
            }
        });
    }
}
