//! CLI: parse a MIDI file with the oracle-verified port and print the exact
//! read-op JSONL the original C++ harness emits (byte-for-byte), so any file
//! can be oracle-checked by diffing `midi_harness` vs `dump-midi`.
//!
//! Usage: dump-midi <file.mid>

use base64::Engine;
use rusty_core::{read_midi, MidiEvent, MidiFile};
use serde_json::Value;
use std::path::PathBuf;

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn event_json(e: &MidiEvent) -> Value {
    serde_json::json!({
        "channel": e.channel,
        "d1": e.data1,
        "d2": e.data2,
        "data_b64": b64(&e.data),
        "delta": e.delta,
        "meta": e.meta_type as u8,
        "tick": e.tick,
        "track": e.track,
        "type": e.event_type as u8,
    })
}

fn read_output(mf: &MidiFile) -> Value {
    serde_json::json!({
        "counts": {
            "all": mf.events().len(),
            "controller": mf.controller_events().len(),
            "lyrics": mf.lyrics_events().len(),
            "program": mf.program_change_events().len(),
            "tempo": mf.tempo_events().len(),
            "timesig": mf.time_signature_events().len(),
        },
        "cursor": mf.lyrics_cursor(),
        "division": mf.division_type() as i32,
        "events_b64": b64(
            serde_json::to_string(
                &mf.events().iter().map(event_json).collect::<Vec<Value>>(),
            )
            .unwrap()
            .as_bytes(),
        ),
        "format": mf.format_type(),
        "lyrics_b64": b64(mf.lyrics().as_bytes()),
        "ok": true,
        "resolution": mf.resolution(),
        "tracks": mf.number_of_tracks(),
    })
}

fn main() {
    let path = match std::env::args().nth(1) {
        Some(p) => PathBuf::from(p),
        None => {
            eprintln!("usage: dump-midi <file.mid>");
            std::process::exit(2);
        }
    };
    let line = match read_midi(&path, false) {
        Ok(mf) => serde_json::to_string(&read_output(&mf)).unwrap(),
        Err(_) => "{\"ok\":false}".to_string(),
    };
    println!("{line}");
}
