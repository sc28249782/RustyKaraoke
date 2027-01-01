//! Sample-accurate karaoke sequencer: schedules a MidiFile's channel events on
//! the sample grid using rusty-core's oracle-pinned tempo-map math, and
//! dispatches them into a `Synth` with transpose / per-channel mute.
//!
//! NOT oracle-gated (spec): the original's MidiSequencer/MidiPlayer are
//! BASS-coupled; behavior is pinned by the unit tests with MockSynth.

use rusty_core::MidiFile;

use crate::synth::Synth;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventKind {
    NoteOn { channel: u8, key: u8, velocity: u8 },
    NoteOff { channel: u8, key: u8 },
    Controller { channel: u8, controller: u8, value: u8 },
    ProgramChange { channel: u8, program: u8 },
    PitchBend { channel: u8, value: i32 },
}

struct Scheduled {
    sample: u64,
    kind: EventKind,
}

pub struct Sequencer {
    schedule: Vec<Scheduled>,
    sample_rate: u32,
    bpm_speed: i32,
    transpose: i32,
    muted: [bool; 16],
    next: usize,
}

/// GM drum channel — never transposed.
const DRUM_CHANNEL: u8 = 9;

impl Sequencer {
    /// Builds the schedule: all channel events at
    /// `round(time_from_tick(tick, bpm_speed) as f64 * rate)` samples, stable
    /// order (tick, then the parser's stable-sorted order). Meta/SysEx dropped.
    pub fn new(midi: &MidiFile, bpm_speed: i32, sample_rate: u32) -> Sequencer {
        let mut schedule: Vec<Scheduled> = Vec::new();
        for e in midi.events() {
            let kind = match e.event_type {
                rusty_core::EventType::NoteOn => {
                    // the parser already normalized vel-0 NoteOn → NoteOff
                    EventKind::NoteOn {
                        channel: e.channel as u8,
                        key: e.data1.clamp(0, 127) as u8,
                        velocity: e.data2.clamp(0, 127) as u8,
                    }
                }
                rusty_core::EventType::NoteOff => EventKind::NoteOff {
                    channel: e.channel as u8,
                    key: e.data1.clamp(0, 127) as u8,
                },
                rusty_core::EventType::Controller => EventKind::Controller {
                    channel: e.channel as u8,
                    controller: e.data1.clamp(0, 127) as u8,
                    value: e.data2.clamp(0, 127) as u8,
                },
                rusty_core::EventType::ProgramChange => EventKind::ProgramChange {
                    channel: e.channel as u8,
                    program: e.data1.clamp(0, 127) as u8,
                },
                rusty_core::EventType::PitchBend => EventKind::PitchBend {
                    channel: e.channel as u8,
                    value: e.data1, // 14-bit, as the parser repacked it
                },
                _ => continue, // Meta, SysEx, Aftertouch variants — M3 scope: dropped
            };
            // f32 seconds (oracle-exact) widened to f64 for the sample mapping —
            // do not "improve" the f32 math.
            let sample = (midi.time_from_tick(e.tick, bpm_speed) as f64
                * sample_rate as f64)
                .round() as u64;
            schedule.push(Scheduled { sample, kind });
        }
        // The schedule is non-decreasing because the parser is tick-stable and
        // time_from_tick is monotonic for positive tempi (PlayerCore clamps
        // bpm_speed so every effective tempo stays > 0 — review finding I1).
        Sequencer {
            schedule,
            sample_rate,
            bpm_speed,
            transpose: 0,
            muted: [false; 16],
            next: 0,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn bpm_speed(&self) -> i32 {
        self.bpm_speed
    }

    pub fn set_transpose(&mut self, transpose: i32) {
        self.transpose = transpose;
    }

    pub fn transpose(&self) -> i32 {
        self.transpose
    }

    pub fn set_channel_mute(&mut self, channel: u8, muted: bool) {
        self.muted[channel as usize & 0x0F] = muted;
    }

    pub fn is_muted(&self, channel: u8) -> bool {
        self.muted[channel as usize & 0x0F]
    }

    /// Last scheduled sample, but never below 1 s of tail so the player keeps
    /// rendering reverb/chorus decay after the last event.
    pub fn total_samples(&self) -> u64 {
        let last = self.schedule.last().map(|s| s.sample).unwrap_or(0);
        last.max(self.sample_rate as u64)
    }

    /// First event at or after `sample` (binary search); implies a reposition.
    pub fn rewind_to_sample(&mut self, sample: u64) -> Option<usize> {
        self.next = self
            .schedule
            .partition_point(|s| s.sample < sample)
            .min(self.schedule.len());
        if self.next < self.schedule.len() {
            Some(self.next)
        } else {
            None
        }
    }

    /// Next event in cursor order (cursor advanced by `dispatch`).
    pub fn next_event_index(&self) -> Option<usize> {
        if self.next < self.schedule.len() {
            Some(self.next)
        } else {
            None
        }
    }

    /// First event at or after `from` in cursor order.
    pub fn next_event_index_from(&self, from: usize) -> Option<usize> {
        if from < self.schedule.len() {
            Some(from)
        } else {
            None
        }
    }

    pub fn event(&self, i: usize) -> (u64, &EventKind) {
        let s = &self.schedule[i];
        (s.sample, &s.kind)
    }

    /// Applies event `i` to the synth: transpose (channels ≠ 9, clamped) and
    /// mute (skipped events are consumed silently; the CALLER decides whether
    /// a mute engage also kills sounding notes — see PlayerCore). Advances the
    /// cursor to `i + 1`.
    pub fn dispatch(&mut self, i: usize, synth: &mut dyn Synth) {
        let kind = self.schedule[i].kind;
        let channel = match kind {
            EventKind::NoteOn { channel, .. }
            | EventKind::NoteOff { channel, .. }
            | EventKind::Controller { channel, .. }
            | EventKind::ProgramChange { channel, .. }
            | EventKind::PitchBend { channel, .. } => channel,
        };
        if self.is_muted(channel) {
            self.next = i + 1;
            return;
        }
        let transpose = if channel == DRUM_CHANNEL { 0 } else { self.transpose };
        match kind {
            EventKind::NoteOn { key, velocity, .. } => {
                synth.note_on(channel, clamp7(key as i32 + transpose), velocity)
            }
            EventKind::NoteOff { key, .. } => {
                synth.note_off(channel, clamp7(key as i32 + transpose), 0)
            }
            EventKind::Controller { controller, value, .. } => {
                synth.control_change(channel, controller, value)
            }
            EventKind::ProgramChange { program, .. } => synth.program_change(channel, program),
            EventKind::PitchBend { value, .. } => synth.pitch_bend(channel, value),
        }
        self.next = i + 1;
    }
}

fn clamp7(v: i32) -> u8 {
    v.clamp(0, 127) as u8
}
