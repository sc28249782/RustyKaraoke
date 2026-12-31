//! Types mirroring the original Midi/MidiEvent.h exactly (discriminant values
//! match the C++ enum values; the golden compare depends on them).

use std::fmt;

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DivisionType {
    Smpte24 = -24,
    Smpte25 = -25,
    Smpte30Drop = -29,
    Smpte30 = -30,
    Invalid = -1,
    Ppq = 0,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Invalid = 0,
    NoteOff = 0x80,
    NoteOn = 0x90,
    NoteAftertouch = 0xA0,
    Controller = 0xB0,
    ProgramChange = 0xC0,
    ChannelAftertouch = 0xD0,
    PitchBend = 0xE0,
    SysEx = 0xF7,
    Meta = 0xFF,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaType {
    SequenceNumber = 0x00,
    TextEvent = 0x01,
    CopyrightNotice = 0x02,
    SequenceTrackName = 0x03,
    InstrumentName = 0x04,
    Lyrics = 0x05,
    Marker = 0x06,
    CuePoint = 0x07,
    MidiChannelPrefix = 0x20,
    EndOfTrack = 0x2F,
    SetTempo = 0x51,
    SmpteOffset = 0x54,
    TimeSignature = 0x58,
    KeySignature = 0x59,
    SequencerSpecific = 0x7F,
    Invalid = 0xFF,
}

impl MetaType {
    /// Original MidiEvent::setMetaType(int mNumber): any unlisted number stays
    /// Invalid. (MidiEvent.cpp maps known numbers only.)
    pub fn from_number(number: u8) -> MetaType {
        match number {
            0x00 => MetaType::SequenceNumber,
            0x01 => MetaType::TextEvent,
            0x02 => MetaType::CopyrightNotice,
            0x03 => MetaType::SequenceTrackName,
            0x04 => MetaType::InstrumentName,
            0x05 => MetaType::Lyrics,
            0x06 => MetaType::Marker,
            0x07 => MetaType::CuePoint,
            0x20 => MetaType::MidiChannelPrefix,
            0x2F => MetaType::EndOfTrack,
            0x51 => MetaType::SetTempo,
            0x54 => MetaType::SmpteOffset,
            0x58 => MetaType::TimeSignature,
            0x59 => MetaType::KeySignature,
            0x7F => MetaType::SequencerSpecific,
            _ => MetaType::Invalid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiEvent {
    pub tick: u32,
    pub delta: u32,
    pub track: i32,
    /// -1 for meta/sysex events, matching the C++ default.
    pub channel: i32,
    pub data1: i32,
    pub data2: i32,
    pub event_type: EventType,
    pub meta_type: MetaType,
    /// Meta or SysEx payload (raw bytes; not UTF-8 decoded).
    pub data: Vec<u8>,
}

impl MidiEvent {
    /// Original MidiEvent::bpm(): 0 for non-tempo events, else 60000000/tempo.
    pub fn bpm(&self) -> f32 {
        if (self.event_type != EventType::Meta) || (self.meta_type != MetaType::SetTempo) {
            return 0.0;
        }
        let d0 = *self.data.first().unwrap_or(&0) as i32;
        let d1 = *self.data.get(1).unwrap_or(&0) as i32;
        let d2 = *self.data.get(2).unwrap_or(&0) as i32;
        let midi_tempo = (d0 << 16) | (d1 << 8) | d2;
        (60000000.0 / midi_tempo as f64) as f32
    }
}

#[derive(Debug)]
pub enum MidiError {
    /// Original read() returned false (bad header, bad chunk, missing file, …).
    Read,
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MidiError::Read => write!(f, "read failed (original returned false)"),
        }
    }
}

impl std::error::Error for MidiError {}
