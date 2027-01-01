//! rusty-core — oracle-verified karaoke core.
//!
//! MIDI parsing and tick/time math are byte-exact ports of the original
//! HandyKaraoke C++ classes, gated by golden files in `../../oracle/`.

pub mod config;
pub mod karaoke;
pub mod import;
pub mod ncn;
pub mod parser;
pub mod songdb;
pub mod time;
pub mod types;

pub use config::Config;
pub use parser::{first_bpm, read_midi, MidiFile};
pub use types::{DivisionType, EventType, MetaType, MidiError, MidiEvent};
