//! Port of the original `MidiFile::read` (Midi/MidiFile.cpp) and
//! `MidiFile::firstBpm` — a direct transliteration at the byte level so the
//! golden oracle compares byte-for-byte.
//!
//! Semantics pinned by the oracle (see oracle/notes.md rulings):
//! - meta/sysex channel stays -1; running status replays the previous status byte;
//! - NoteOn with velocity 0 becomes NoteOff;
//! - PitchBend is repacked into data1 (14-bit), data2 = 0;
//! - channel event data1/data2 come from *signed* char reads;
//! - lyrics: FF 05 events accumulate raw data via Qt's UTF-8 conversion
//!   (from_utf8_lossy here); otherwise the KARA text path decodes via the
//!   pinned TIS-620 codec (harness pins codecForLocale("TIS-620"));
//! - firstBpm scans for the single byte 0x51 (the original's char truncation
//!   of 0xFF51) and returns 120 on any ambiguity.

use crate::types::{DivisionType, EventType, MetaType, MidiError, MidiEvent};
use std::path::Path;

pub struct MidiFile {
    format_type: i32,
    number_of_tracks: i32,
    resolution: i32,
    division: DivisionType,

    lyrics: String,
    lyrics_cursor: Vec<i64>,

    events: Vec<MidiEvent>,
    tempo_events: Vec<MidiEvent>,
    lyrics_events: Vec<MidiEvent>,
    controller_events: Vec<MidiEvent>,
    program_change_events: Vec<MidiEvent>,
    time_signature_events: Vec<MidiEvent>,

    single_tempo: bool,
}

impl MidiFile {
    pub fn format_type(&self) -> i32 {
        self.format_type
    }
    pub fn number_of_tracks(&self) -> i32 {
        self.number_of_tracks
    }
    pub fn resolution(&self) -> i32 {
        self.resolution
    }
    pub fn division_type(&self) -> DivisionType {
        self.division
    }
    pub fn lyrics(&self) -> &str {
        &self.lyrics
    }
    pub fn lyrics_cursor(&self) -> &[i64] {
        &self.lyrics_cursor
    }
    pub fn events(&self) -> &[MidiEvent] {
        &self.events
    }
    pub fn tempo_events(&self) -> &[MidiEvent] {
        &self.tempo_events
    }
    pub fn lyrics_events(&self) -> &[MidiEvent] {
        &self.lyrics_events
    }
    pub fn controller_events(&self) -> &[MidiEvent] {
        &self.controller_events
    }
    pub fn program_change_events(&self) -> &[MidiEvent] {
        &self.program_change_events
    }
    pub fn time_signature_events(&self) -> &[MidiEvent] {
        &self.time_signature_events
    }
    pub fn is_single_tempo(&self) -> bool {
        self.single_tempo
    }
    pub fn set_single_tempo(&mut self, single: bool) {
        self.single_tempo = single;
    }
}

/// Original: `bool MidiFile::read(const QString &file, bool seekFileChunkID)`.
pub fn read_midi(path: &Path, seek_file_chunk_id: bool) -> Result<MidiFile, MidiError> {
    if !path.exists() {
        return Err(MidiError::Read);
    }
    let bytes = std::fs::read(path).map_err(|_| MidiError::Read)?;
    parse(&bytes, seek_file_chunk_id)
}

// ---------------------------------------------------------------- byte reader

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn at_end(&self) -> bool {
        self.pos >= self.data.len()
    }

    fn read_n(&mut self, n: usize) -> &'a [u8] {
        let end = (self.pos + n).min(self.data.len());
        let s = &self.data[self.pos..end];
        self.pos = end;
        s
    }

    fn u16(&mut self) -> u16 {
        let b = self.read_n(2);
        ((b.first().copied().unwrap_or(0) as u16) << 8) | b.get(1).copied().unwrap_or(0) as u16
    }

    fn u32(&mut self) -> u32 {
        let b = self.read_n(4);
        ((b.first().copied().unwrap_or(0) as u32) << 24)
            | ((b.get(1).copied().unwrap_or(0) as u32) << 16)
            | ((b.get(2).copied().unwrap_or(0) as u32) << 8)
            | b.get(3).copied().unwrap_or(0) as u32
    }

    /// `in->getChar(&c)` — signed char read; 0 past end (unreachable in goldens).
    fn get_char(&mut self) -> i32 {
        let b = self.read_n(1).first().copied().unwrap_or(0);
        b as i8 as i32
    }

    /// Original `readVariableLengthQuantity`: do/while over getChar.
    fn vlq(&mut self) -> u32 {
        let mut value: u32 = 0;
        loop {
            let b = self.read_n(1).first().copied().unwrap_or(0);
            value = (value << 7) | (b & 0x7F) as u32;
            if (b & 0x80) != 0x80 || self.at_end() {
                break;
            }
        }
        value
    }
}

// -------------------------------------------------------------------- parsing

struct FileBuilder {
    format_type: i32,
    number_of_tracks: i32,
    resolution: i32,
    division: DivisionType,
    events: Vec<MidiEvent>,
    tempo_events: Vec<MidiEvent>,
    lyrics_events: Vec<MidiEvent>,
    text_events: Vec<MidiEvent>,
    controller_events: Vec<MidiEvent>,
    program_change_events: Vec<MidiEvent>,
    time_signature_events: Vec<MidiEvent>,
}

impl FileBuilder {
    fn new() -> Self {
        FileBuilder {
            format_type: 1,
            number_of_tracks: 0,
            resolution: 0,
            division: DivisionType::Ppq,
            events: Vec::new(),
            tempo_events: Vec::new(),
            lyrics_events: Vec::new(),
            text_events: Vec::new(),
            controller_events: Vec::new(),
            program_change_events: Vec::new(),
            time_signature_events: Vec::new(),
        }
    }

    // 8-argument signature mirrors the original MidiFile::createMidiEvent exactly.
    #[allow(clippy::too_many_arguments)]
    fn create_midi_event(
        &mut self,
        track: i32,
        tick: u32,
        delta: u32,
        ev_type: EventType,
        ch: i32,
        data1: i32,
        data2: i32,
    ) {
        self.events.push(MidiEvent {
            tick,
            delta,
            track,
            channel: ch,
            data1,
            data2,
            event_type: ev_type,
            meta_type: MetaType::Invalid,
            data: Vec::new(),
        });
    }

    fn create_meta_event(&mut self, track: i32, tick: u32, delta: u32, number: i32, data: &[u8]) {
        let meta_type = MetaType::from_number(number as u8);
        let e = MidiEvent {
            tick,
            delta,
            track,
            channel: -1,
            data1: 0,
            data2: 0,
            event_type: EventType::Meta,
            meta_type,
            data: data.to_vec(),
        };
        if meta_type == MetaType::SetTempo {
            self.tempo_events.push(e.clone());
        }
        if meta_type == MetaType::Lyrics {
            self.lyrics_events.push(e.clone());
        }
        if meta_type == MetaType::TextEvent {
            self.text_events.push(e.clone());
        }
        if meta_type == MetaType::TimeSignature {
            self.time_signature_events.push(e.clone());
        }
        self.events.push(e);
    }

    fn create_sysex_event(&mut self, track: i32, tick: u32, delta: u32, data: &[u8]) {
        self.events.push(MidiEvent {
            tick,
            delta,
            track,
            channel: -1,
            data1: 0,
            data2: 0,
            event_type: EventType::SysEx,
            meta_type: MetaType::Invalid,
            data: data.to_vec(),
        });
    }
}

fn parse(data: &[u8], seek_file_chunk_id: bool) -> Result<MidiFile, MidiError> {
    let mut r = Reader { data, pos: 0 };
    let mut b = FileBuilder::new();

    let chunk_id = r.read_n(4);
    if !seek_file_chunk_id && chunk_id != b"MThd" {
        return Err(MidiError::Read);
    }

    let chunk_size = r.u32();
    let _chunk_start = r.pos;
    if chunk_size != 6 {
        return Err(MidiError::Read);
    }

    b.format_type = r.u16() as i32;
    b.number_of_tracks = r.u16() as i32;

    let div = r.read_n(2);
    let div0 = div.first().copied().unwrap_or(0);
    let div1 = div.get(1).copied().unwrap_or(0);
    match div0 as i8 {
        -24 => {
            b.division = DivisionType::Smpte24;
            b.resolution = div1 as i32;
        }
        -25 => {
            b.division = DivisionType::Smpte25;
            b.resolution = div1 as i32;
        }
        -29 => {
            b.division = DivisionType::Smpte30Drop;
            b.resolution = div1 as i32;
        }
        -30 => {
            b.division = DivisionType::Smpte30;
            b.resolution = div1 as i32;
        }
        _ => {
            b.division = DivisionType::Ppq;
            b.resolution = (div1 as i32) | ((div0 as i32) << 8);
        }
    }

    for t in 0..b.number_of_tracks {
        let chunk_id = r.read_n(4);
        let chunk_size = r.u32();
        let chunk_start = r.pos;

        if chunk_id != b"MTrk" {
            return Err(MidiError::Read);
        }

        let mut tick: u32 = 0;
        let mut running_status: u8 = 0;
        let mut end_of_track = false;

        while r.pos < chunk_start + chunk_size as usize && !end_of_track && !r.at_end() {
            let delta = r.vlq();
            tick = tick.wrapping_add(delta);
            let mut status = r.read_n(1).first().copied().unwrap_or(0);

            if (status & 0x80) == 0 {
                status = running_status;
                r.pos -= 1;
            } else {
                running_status = status;
            }

            match status & 0xF0 {
                0x80 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    let d2 = r.get_char();
                    b.create_midi_event(t, tick, delta, EventType::NoteOff, ch, d1, d2);
                }
                0x90 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    let d2 = r.get_char();
                    if d2 != 0 {
                        b.create_midi_event(t, tick, delta, EventType::NoteOn, ch, d1, d2);
                    } else {
                        b.create_midi_event(t, tick, delta, EventType::NoteOff, ch, d1, 0);
                    }
                }
                0xA0 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    let d2 = r.get_char();
                    b.create_midi_event(t, tick, delta, EventType::NoteAftertouch, ch, d1, d2);
                }
                0xB0 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    let d2 = r.get_char();
                    b.create_midi_event(t, tick, delta, EventType::Controller, ch, d1, d2);
                    if let Some(e) = b.events.last() {
                        b.controller_events.push(e.clone());
                    }
                }
                0xC0 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    b.create_midi_event(t, tick, delta, EventType::ProgramChange, ch, d1, 0);
                    if let Some(e) = b.events.last() {
                        b.program_change_events.push(e.clone());
                    }
                }
                0xD0 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    b.create_midi_event(t, tick, delta, EventType::ChannelAftertouch, ch, d1, 0);
                }
                0xE0 => {
                    let ch = (status & 0x0F) as i32;
                    let d1 = r.get_char();
                    let d2 = r.get_char();
                    let pitch = ((d2 & 0x7F) << 7) | (d1 & 0x7F);
                    b.create_midi_event(t, tick, delta, EventType::PitchBend, ch, pitch, 0);
                }
                0xF0 => match status {
                    0xF0 | 0xF7 => {
                        let lenght = r.vlq();
                        let mut data = vec![status];
                        data.extend_from_slice(r.read_n(lenght as usize));
                        b.create_sysex_event(t, tick, delta, &data);
                    }
                    0xFF => {
                        let number = r.get_char();
                        let lenght = r.vlq();
                        let data = r.read_n(lenght as usize).to_vec();
                        b.create_meta_event(t, tick, delta, number, &data);
                        if number as u8 == 0x2F {
                            end_of_track = true;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        // Skip extra data at end of track / unrecognized chunks.
        r.pos = chunk_start + chunk_size as usize;
    }

    // Stable sort by tick, as qStableSort does.
    b.events.sort_by_key(|e| e.tick);
    b.tempo_events.sort_by_key(|e| e.tick);
    b.lyrics_events.sort_by_key(|e| e.tick);
    b.text_events.sort_by_key(|e| e.tick);
    b.controller_events.sort_by_key(|e| e.tick);
    b.program_change_events.sort_by_key(|e| e.tick);
    b.time_signature_events.sort_by_key(|e| e.tick);

    // Lyrics assembly — original lines 280-325.
    let mut lyrics = String::new();
    let mut lyrics_cursor: Vec<i64> = Vec::new();

    if !b.lyrics_events.is_empty() {
        for e in &b.lyrics_events {
            // QString(e->data()): Qt decodes as UTF-8 leniently (U+FFFD on invalid).
            let lyr = String::from_utf8_lossy(&e.data);
            for c in lyr.chars() {
                for _ in 0..c.len_utf16() {
                    lyrics_cursor.push(e.tick as i64);
                }
                lyrics.push(c);
            }
        }
    } else {
        let mut karaoke_text_tracks: Vec<i32> = Vec::new();
        for e in &b.events {
            if e.meta_type != MetaType::SequenceTrackName {
                continue;
            }
            let name: String = e.data.iter().map(|&c| c as char).collect(); // fromLatin1
            let name = name.trim();
            if name.eq_ignore_ascii_case("Words") || name.eq_ignore_ascii_case("Lyrics") {
                karaoke_text_tracks.push(e.track);
            }
        }

        for e in &b.text_events {
            if !karaoke_text_tracks.contains(&e.track) {
                continue;
            }
            let text = decode_tis620(&e.data); // fromLocal8Bit, pinned TIS-620 codec
            if text.starts_with('@') {
                continue;
            }
            for c in text.chars() {
                if c == '\\' || c == '/' {
                    if !lyrics.is_empty() && !lyrics.ends_with('\n') {
                        lyrics.push('\n');
                        lyrics_cursor.push(e.tick as i64);
                    }
                    continue;
                }
                lyrics.push(c);
                lyrics_cursor.push(e.tick as i64);
            }
        }
    }

    Ok(MidiFile {
        format_type: b.format_type,
        number_of_tracks: b.number_of_tracks,
        resolution: b.resolution,
        division: b.division,
        lyrics,
        lyrics_cursor,
        events: b.events,
        tempo_events: b.tempo_events,
        lyrics_events: b.lyrics_events,
        controller_events: b.controller_events,
        program_change_events: b.program_change_events,
        time_signature_events: b.time_signature_events,
        single_tempo: false,
    })
}

// --------------------------------------------------------------- firstBpm

/// Original static `MidiFile::firstBpm(const QString&)` — transliterated
/// including its quirks (scan for the single byte 0x51; returns 0/120 on
/// exactly the same paths).
pub fn first_bpm(path: &Path) -> i32 {
    if !path.exists() {
        return 0;
    }
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(_) => return 0, // open() fails -> `return false;` -> 0
    };
    let mut r = Reader {
        data: &data,
        pos: 0,
    };

    r.read_n(4); // cId (unchecked, as the original)
    let c_size = r.u32();
    if c_size != 6 {
        return 0;
    }
    let f_type = r.u16();
    let n_tracks = r.u16();
    if f_type == 2 {
        return 0;
    }
    r.read_n(2); // divResolution (ignored, as the original)

    for _ in 0..n_tracks {
        let id = r.read_n(4);
        let c_size = r.u32();
        if id != b"MTrk" {
            return 0;
        }
        r.pos += c_size as usize;
    }

    r.pos = 0;
    // Original: buffer.indexOf((char)0xFF51) == indexOf(0x51) — char truncation.
    let index = data.iter().position(|&b| b == 0x51);
    let index = match index {
        Some(i) => i,
        None => return 120,
    };
    r.pos = index;
    let meta_number = r.get_char();
    let lenght = r.vlq();
    if meta_number != 0x51 || lenght != 3 {
        return 120;
    }
    let d = r.read_n(3);
    let midi_tempo = ((d[0] as i32) << 16) | ((d[1] as i32) << 8) | d[2] as i32;
    60000000 / midi_tempo
}

// ------------------------------------------------------------- TIS-620 codec

/// Qt "TIS-620" codec decode (codecForLocale pinned by the harness).
/// Qt aliases TIS-620 to its CP874 table: 0x80-0xA0 follow the Windows-874
/// mapping (punctuation from CP1252), 0xA1-0xDA -> U+0E01..U+0E3A,
/// 0xDF-0xFB -> U+0E3F..U+0E5B; unassigned bytes -> U+FFFD.
pub(crate) fn decode_tis620(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| tis620_char(b)).collect()
}

fn tis620_char(b: u8) -> char {
    match b {
        0x00..=0x7F => b as char,
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8B => '\u{2039}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9F => '\u{017D}',
        0xA0 => '\u{00A0}',
        0xA1..=0xDA => char::from_u32(0x0E01 + (b as u32 - 0xA1)).unwrap_or('\u{FFFD}'),
        0xDF => '\u{0E3F}',
        0xE0..=0xFB => char::from_u32(0x0E40 + (b as u32 - 0xE0)).unwrap_or('\u{FFFD}'),
        _ => '\u{FFFD}',
    }
}
