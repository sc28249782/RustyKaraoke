use rusty_core::songdb::SongDb;
use rusty_core::read_midi;

/// Song end in ms via the M1 time math (port of MidiPlayer::EndSongTime).
fn end_ms(m: &rusty_core::MidiFile) -> f32 {
    let last_tick = m
        .events()
        .iter()
        .map(|e| e.tick)
        .max()
        .unwrap_or(0);
    m.time_from_tick(last_tick, 0) * 1000.0
}

/// Bridge surface exposed to the original HandyKaraoke C++ GUI (cxx).
///
/// The C++ side links this static lib and calls these functions through the
/// generated `cxxgen` header — this is the "reuse old GUI first" path: the
/// Widgets UI stays untouched, the backend (parser / DB / audio) comes from
/// our Rust crates.
#[cxx::bridge]
pub mod ffi {
    extern "Rust" {
        /// Song count in a rebuilt HandyKaraoke-format SQLite database.
        fn song_count(db_path: &str) -> i64;
        /// Total play time of a MIDI/KAR file in ms (M1 time math).
        fn midi_duration_ms(path: &str) -> i32;
        /// Rebuilt song title lookup (TIS-620 converted to UTF-8).
        fn song_title(db_path: &str, index: i32) -> String;
    }
}

fn song_count(db_path: &str) -> i64 {
    match SongDb::open(std::path::Path::new(db_path)) {
        Ok(db) => db.rows().len() as i64,
        Err(e) => -1,
    }
}

fn midi_duration_ms(path: &str) -> i32 {
    match read_midi(std::path::Path::new(path), false) {
        Ok(m) => end_ms(&m) as i32,
        Err(e) => -1,
    }
}

fn song_title(db_path: &str, index: i32) -> String {
    match SongDb::open(std::path::Path::new(db_path)) {
        Ok(db) => {
            let songs = db.rows();
            songs
                .get(index.max(0) as usize)
                .map(|s| s.name.clone())
                .unwrap_or_default()
        }
        Err(_) => String::new(),
    }
}
