//! M5: song list as a QML list model (qtbridge `Base = QListModel`).
//!
//! Incremental search over the 95k-row SQLite database (owner rule:
//! never list everything; first 150 matches). Rows are
//! `(display_title, db_row_index)` so the Player can start the right song.

// Attribute macros applied to the `mod` itself resolve at file scope, so the
// qtbridge imports live here (outside the qobject mod block).
// The mod-level qobject expands qproperty!/qsignal/qslot usages internally
// (macro expansion sees the whole crate), so only the used traits/macros
// need importing here.
use qtbridge::{qobject, QListModel, QListModelBase};

#[qobject(Singleton, Base = QListModel)]
pub mod songs {
    // `use` imports at file scope are not inherited into child modules.
    use super::{QListModel, QListModelBase};
    use rusty_core::songdb::SongDb;

    pub const MAX_ROWS: usize = 150;

    #[derive(Default)]
    pub struct SongsModel {
        rows: Vec<(String, i32)>,
        db: Option<SongDb>,
        db_path: Option<String>,
        match_count: usize,
    }

    impl QListModel for SongsModel {
        type Item = (String, i32);

        fn len(&self) -> usize {
            self.rows.len()
        }

        fn get(&self, index: usize) -> Option<&Self::Item> {
            self.rows.get(index)
        }

        // reset() = begin_reset_model + reset_unnotified + end_reset_model —
        // the caller has already replaced `self.rows`, so this MUST be a
        // no-op (clearing here wiped the fresh data: list stayed empty).
        fn reset_unnotified(&mut self) {}
    }

    impl SongsModel {
        fn open_db(&mut self) {
            if self.db.is_some() {
                return;
            }
            let Some(path) = self.db_path.clone() else {
                return;
            };
            match SongDb::open(std::path::Path::new(&path)) {
                Ok(db) => self.db = Some(db),
                Err(e) => eprintln!("songs model: cannot open {path}: {e}"),
            }
        }

        #[qslot]
        pub fn set_db_path(&mut self, path: String) {
            self.db_path = Some(path);
            self.open_db();
        }

        /// qslot — QML TextField calls this on every keystroke.
        #[qslot]
        pub fn search(&mut self, query: String) {
            self.open_db();
            let Some(db) = &self.db else {
                self.match_count = 0;
                self.reset();
                return;
            };
            let all = db.rows();
            let q = query.to_lowercase();
            let mut rows = Vec::new();
            let mut count = 0usize;
            for (db_index, r) in all.iter().enumerate() {
                let hit = q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.artist.to_lowercase().contains(&q);
                if !hit {
                    continue;
                }
                count += 1;
                if count > MAX_ROWS {
                    break;
                }
                rows.push((format!("{} — {}", r.name, r.artist), db_index as i32));
            }
            self.match_count = count;
            self.match_count_changed();
            self.rows = rows;
            self.reset();
        }

        // qproperty — "พบ N จาก 95665" hint for the status line.
        qproperty!("match_count", Member = match_count, Notify = match_count_changed);

        #[qsignal]
        fn match_count_changed(&mut self){}
    }
}
