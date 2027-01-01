//! M4 Task 3: application shell — config, song browser, selection.
//! Playback wiring lands in Task 5 (playback.rs).

use eframe::egui;
use rusty_core::config::Config;
use rusty_core::songdb::{SongDb, SongRow};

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

pub struct RustyApp {
    pub config: Config,
    pub db: Option<SongDb>,
    pub rows: Vec<SongRow>,
    pub filtered: Vec<usize>,
    pub query: String,
    pub selected: Option<usize>,
    pub status: String,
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
        };
        app.refilter();
        app
    }

    pub fn refilter(&mut self) {
        self.filtered = filter_songs(&self.rows, &self.query);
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
                self.status = format!("selected: {}", self.rows[i].name);
            }
        });
    }
}
