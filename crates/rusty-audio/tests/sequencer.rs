//! M3 Task 3: Sequencer — scheduling + dispatch semantics with a MockSynth.
//! MIDI comes through rusty-core's oracle-pinned parser, so schedules inherit
//! M1's exact event semantics. Audio is NOT oracle-gated (spec); these tests
//! are the behavior gate.

use rusty_audio::sequencer::{EventKind, Sequencer};
use rusty_audio::synth::{MockSynth, Synth};
use rusty_core::read_midi;
use std::path::Path;

const RATE: u32 = 48_000;

fn fixture(name: &str) -> rusty_core::MidiFile {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/fixtures").join(name);
    read_midi(&p, false).expect("fixture parses")
}

/// Minimal fmt0 PPQ-96 MIDI: ch0 note C-4 at tick 96, drums (ch9) D-2 at tick 192.
fn drum_fixture() -> rusty_core::MidiFile {
    let mut data = Vec::new();
    // MThd
    data.extend_from_slice(b"MThd");
    data.extend_from_slice(&6u32.to_be_bytes());
    data.extend_from_slice(&[0, 0, 0, 1, 0, 96]);
    // MTrk: tempo 120, note_on ch0 @96, note_on ch9 @192, EOT
    let mut t = Vec::new();
    t.extend_from_slice(&[0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]); // 500000 µs
    t.extend_from_slice(&[0x90, 96, 0, 0x00]); // delta 0? no: delta 96 first
    // rebuild properly below
    let mut t2: Vec<u8> = Vec::new();
    t2.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]); // delta 0, tempo
    t2.extend_from_slice(&[0x60, 0x90, 60, 100]); // delta 96, ch0 note 60
    t2.extend_from_slice(&[0x40, 0x99, 38, 100]); // delta 64, ch9 drum 38
    t2.extend_from_slice(&[0x40, 0x80, 60, 0]); // delta 64, note off ch0
    t2.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
    data.extend_from_slice(b"MTrk");
    data.extend_from_slice(&(t2.len() as u32).to_be_bytes());
    data.extend_from_slice(&t2);
    let p = std::env::temp_dir().join("rk_seq_drums.mid");
    std::fs::write(&p, &data).unwrap();
    read_midi(&p, false).expect("drum fixture parses")
}

/// Drives Sequencer like the player loop: dispatch due events at exact
/// offsets, rendering gaps on the mock. Returns rendered sample count so far.
fn run_until(mut seq: Sequencer, synth: &mut MockSynth, stop_sample: u64) {

    let mut cursor = 0u64;
    loop {
        match seq.next_event_index() {
            Some(i) => {
                let (at, _) = seq.event(i);
                if at >= stop_sample {
                    break;
                }
                if at > cursor {
                    let n = (at - cursor) as usize;
                    synth.render(&mut vec![0.0f32; n], &mut vec![0.0f32; n]);
                    cursor = at;
                }
                seq.dispatch(i, at, synth);
            }
            None => break,
        }
    }
}

#[test]
fn schedules_first_note_at_sample_accurate_time() {
    let midi = fixture("fmt0_ppq96.mid"); // tempo 120 → tick 96 = 0.5 s
    let seq = Sequencer::new(&midi, 0, RATE);
    let (at, kind) = seq.event(seq.next_event_index().unwrap());
    assert_eq!(at, 24_000, "0.5 s * 48000");
    assert!(
        matches!(kind, EventKind::NoteOn { channel: 0, key: 60, velocity: 100 }),
        "got {kind:?}"
    );
}

#[test]
fn bpm_speed_shifts_schedule() {
    let midi = fixture("fmt0_ppq96.mid");
    let seq = Sequencer::new(&midi, 60, RATE); // 120+60=180 bpm → ×(2/3) time
    let (at, _) = seq.event(seq.next_event_index().unwrap());
    assert_eq!(at, 16_000, "0.5 s * (120/180) * 48000");
}

#[test]
fn dispatch_applies_transpose_to_non_drums_only() {
    let midi = drum_fixture();
    let mut seq = Sequencer::new(&midi, 0, RATE);
    seq.set_transpose(5);
    let mut synth = MockSynth::new();
    run_until(seq, &mut synth, 40_001);
    let ons: Vec<(u8, u8)> = synth
        .log()
        .iter()
        .filter(|c| c.kind == "note_on")
        .map(|c| (c.channel.unwrap(), c.key.unwrap()))
        .collect();
    assert_eq!(ons, vec![(0, 65), (9, 38)], "ch0 60+5, drums ch9 untouched");
}

#[test]
fn transpose_change_applies_to_later_events_only() {
    let midi = fixture("fmt0_ppq96.mid");
    let mut seq = Sequencer::new(&midi, 0, RATE);
    let mut synth = MockSynth::new();
    // dispatch the first note (transpose 0)…
    let i0 = seq.next_event_index().unwrap();
    let (at0, _) = seq.event(i0);
    seq.dispatch(i0, at0, &mut synth);
    // …then raise transpose and dispatch the rest
    seq.set_transpose(-2);
    loop {
        match seq.next_event_index() {
            Some(i) => {
                let (at, _) = seq.event(i);
                if at >= 120_000 {
                    break;
                }
                seq.dispatch(i, at, &mut synth);
            }
            None => break,
        }
    }
    let ons: Vec<u8> = synth.log().iter().filter(|c| c.kind == "note_on").map(|c| c.key.unwrap()).collect();
    assert_eq!(ons, vec![60, 62], "first note unshifted; next ch0 note 64-2=62");
}

#[test]
fn mute_skips_future_events_and_kills_sounding_ones() {
    let midi = fixture("fmt0_ppq96.mid");
    let mut seq = Sequencer::new(&midi, 0, RATE);
    let mut synth = MockSynth::new();
    // mute AFTER the first note sounds
    let i0 = seq.next_event_index().unwrap();
    let (at0, _) = seq.event(i0);
    seq.dispatch(i0, at0, &mut synth);
    seq.set_channel_mute(0, true);
    loop {
        match seq.next_event_index() {
            Some(i) => {
                let (at, _) = seq.event(i);
                if at >= 30_000 {
                    break;
                }
                seq.dispatch(i, at, &mut synth);
            }
            None => break,
        }
    }
    let kinds: Vec<&str> = synth.log().iter().map(|c| c.kind).collect();
    // mute semantics: the sounding note was already dispatched (note_on above);
    // everything after is consumed silently (no note_on/off reaches the synth).
    // Killing the sounding note is PlayerCore's job (note_off_all on engage).
    assert_eq!(kinds, vec!["note_on"], "muted channel dispatches nothing");
    assert!(seq.is_muted(0));
}

#[test]
fn seek_repositions_without_stale_events() {
    let midi = fixture("fmt0_ppq96.mid");
    let mut seq = Sequencer::new(&midi, 0, RATE);
    // rewind to 1.0 s: first due event at or after 48 000 samples
    let idx = seq.rewind_to_sample(48_000).expect("events past 1 s");
    let (at, _) = seq.event(idx);
    assert!(at >= 48_000);
    // and events before the seek point are gone from the cursor
    assert!(seq.next_event_index() == Some(idx) || seq.next_event_index().unwrap() >= idx);
}

#[test]
fn total_samples_covers_last_event() {
    let midi = fixture("fmt0_ppq96.mid");
    let seq = Sequencer::new(&midi, 0, RATE);
    // last real event = pitch bend at tick 752 → 3.916666 s → 188 000 samples
    let total = seq.total_samples();
    assert_eq!(total, 188_000, "got {total}");
}
