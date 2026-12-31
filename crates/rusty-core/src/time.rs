//! Port of MidiFile's tick/time/bar math (Midi/MidiFile.cpp lines 384-593 and
//! MidiHelper::calculateBeats/getNumberBeatInBar), transliterated with the
//! original's exact float/double/integer conversion order. Oracle compare is
//! f32-bit-exact for float outputs (harness compiled with -ffp-contract=off).

use crate::parser::MidiFile;
use crate::types::DivisionType;

#[derive(Debug, Clone, Copy)]
struct SignatureBeat {
    n_beat: i32,
    n_beat_in_bar: i32,
}

/// MidiHelper::getNumberBeatInBar — int result of double math, exactly as written.
fn get_number_beat_in_bar(numerator: i32, denominator: i32) -> i32 {
    let d = 2.0f64.powi(denominator) as i32; // int d = qPow(2, denominator);
    let mut value = match d {
        2 | 4 => numerator,
        8 => (numerator as f64 * 0.5) as i32,
        16 => (numerator as f64 * 0.25) as i32,
        _ => 4,
    };
    if value == 16 || value == 8 {
        value = 4;
    }
    if value == 12 {
        value = 6;
    }
    value
}

impl MidiFile {
    /// MidiHelper::calculateBeats (events().back() read in the original is an
    /// unused variable; empty-event files are UB there — we return an empty
    /// list instead; the golden harness never exercises that path).
    fn calculate_beats(&self) -> Vec<SignatureBeat> {
        let mut beats = Vec::new();
        for evt in self.time_signature_events() {
            let n_beat_in_bar = get_number_beat_in_bar(
                *evt.data.first().unwrap_or(&0) as i8 as i32,
                *evt.data.get(1).unwrap_or(&0) as i8 as i32,
            );
            if n_beat_in_bar <= 0 {
                continue;
            }
            beats.push(SignatureBeat {
                n_beat: self.beat_from_tick(evt.tick) as i32,
                n_beat_in_bar,
            });
        }
        beats
    }

    pub fn beat_from_tick(&self, tick: u32) -> f32 {
        match self.division_type() {
            DivisionType::Ppq => (tick as f32) / self.resolution() as f32,
            DivisionType::Smpte24 => ((tick as f32) as f64 / 24.0) as f32,
            DivisionType::Smpte25 => ((tick as f32) as f64 / 25.0) as f32,
            DivisionType::Smpte30Drop => ((tick as f32) as f64 / 29.97) as f32,
            DivisionType::Smpte30 => ((tick as f32) as f64 / 30.0) as f32,
            _ => 0.0,
        }
    }

    pub fn time_from_tick(&self, tick: u32, bpm_speed: i32) -> f32 {
        match self.division_type() {
            DivisionType::Ppq => {
                let mut tempo_event_time: f32 = 0.0;
                let mut tempo_event_tick: u32 = 0;
                let mut tempo: f32 = 120.0 + bpm_speed as f32;
                for e in self.tempo_events() {
                    if e.tick >= tick {
                        break;
                    }
                    tempo_event_time += ((e.tick.wrapping_sub(tempo_event_tick)) as f32)
                        / self.resolution() as f32
                        / (tempo / 60.0);
                    tempo_event_tick = e.tick;
                    tempo = e.bpm() + bpm_speed as f32;
                    if self.is_single_tempo() {
                        break;
                    }
                }
                tempo_event_time
                    + ((tick.wrapping_sub(tempo_event_tick)) as f32)
                        / self.resolution() as f32
                        / (tempo / 60.0)
            }
            DivisionType::Smpte24 => {
                ((tick as f32) as f64 / (self.resolution() as f64 * 24.0)) as f32
            }
            DivisionType::Smpte25 => {
                ((tick as f32) as f64 / (self.resolution() as f64 * 25.0)) as f32
            }
            DivisionType::Smpte30Drop => {
                ((tick as f32) as f64 / (self.resolution() as f64 * 29.97)) as f32
            }
            DivisionType::Smpte30 => {
                ((tick as f32) as f64 / (self.resolution() as f64 * 30.0)) as f32
            }
            _ => 0.0,
        }
    }

    pub fn tick_from_time(&self, time: f32, bpm_speed: i32) -> u32 {
        match self.division_type() {
            DivisionType::Ppq => {
                let mut tempo_event_time: f32 = 0.0;
                let mut tempo_event_tick: u32 = 0;
                let mut tempo: f32 = 120.0 + bpm_speed as f32;
                for e in self.tempo_events() {
                    let next_tempo_event_time = tempo_event_time
                        + ((e.tick.wrapping_sub(tempo_event_tick)) as f32)
                            / self.resolution() as f32
                            / (tempo / 60.0);
                    if next_tempo_event_time >= time {
                        break;
                    }
                    tempo_event_time = next_tempo_event_time;
                    tempo_event_tick = e.tick;
                    tempo = e.bpm() + bpm_speed as f32;
                    if self.is_single_tempo() {
                        break;
                    }
                }
                tempo_event_tick.wrapping_add(
                    ((time - tempo_event_time) * (tempo / 60.0) * self.resolution() as f32) as u32,
                )
            }
            DivisionType::Smpte24 => {
                ((time * self.resolution() as f32) as f64 * 24.0) as u32
            }
            DivisionType::Smpte25 => {
                ((time * self.resolution() as f32) as f64 * 25.0) as u32
            }
            DivisionType::Smpte30Drop => {
                ((time * self.resolution() as f32) as f64 * 29.97) as u32
            }
            DivisionType::Smpte30 => {
                ((time * self.resolution() as f32) as f64 * 30.0) as u32
            }
            _ => 0,
        }
    }

    pub fn tick_from_time_ms(&self, ms_time: i64, bpm_speed: i32) -> u32 {
        match self.division_type() {
            DivisionType::Ppq => {
                let mut tempo_event_time: f32 = 0.0;
                let mut tempo_event_tick: u32 = 0;
                let mut tempo: f32 = 120.0 + bpm_speed as f32;
                for e in self.tempo_events() {
                    let next_tempo_event_time = tempo_event_time
                        + ((e.tick.wrapping_sub(tempo_event_tick)) as f32)
                            / self.resolution() as f32
                            / (tempo / 60000.0);
                    if next_tempo_event_time >= ms_time as f32 {
                        break;
                    }
                    tempo_event_time = next_tempo_event_time;
                    tempo_event_tick = e.tick;
                    tempo = e.bpm() + bpm_speed as f32;
                    if self.is_single_tempo() {
                        break;
                    }
                }
                tempo_event_tick.wrapping_add(
                    ((ms_time as f32 - tempo_event_time)
                        * (tempo / 60000.0)
                        * self.resolution() as f32) as u32,
                )
            }
            // Original quirk kept: (uint32_t)(msTime * fResolution * fps) * 1000.
            DivisionType::Smpte24 => {
                (((ms_time * self.resolution() as i64) as f64 * 24.0) as u32).wrapping_mul(1000)
            }
            DivisionType::Smpte25 => {
                (((ms_time * self.resolution() as i64) as f64 * 25.0) as u32).wrapping_mul(1000)
            }
            DivisionType::Smpte30Drop => {
                (((ms_time * self.resolution() as i64) as f64 * 29.97) as u32).wrapping_mul(1000)
            }
            DivisionType::Smpte30 => {
                (((ms_time * self.resolution() as i64) as f64 * 30.0) as u32).wrapping_mul(1000)
            }
            _ => 0,
        }
    }

    pub fn tick_from_beat(&self, beat: f32) -> u32 {
        match self.division_type() {
            DivisionType::Ppq => (beat * self.resolution() as f32) as u32,
            DivisionType::Smpte24 => (beat as f64 * 24.0) as u32,
            DivisionType::Smpte25 => (beat as f64 * 25.0) as u32,
            DivisionType::Smpte30Drop => (beat as f64 * 29.97) as u32,
            DivisionType::Smpte30 => (beat as f64 * 30.0) as u32,
            _ => u32::MAX, // C++ returns (uint32_t)-1
        }
    }

    pub fn tick_from_bar(&self, bar_number: i32) -> u32 {
        let mut result: u32 = 0;
        let mut last_bar: u32 = 0;
        let mut last_beat: u32 = 0;
        let mut last_beat_in_bar: u32 = 4;

        for sb in self.calculate_beats() {
            // C++ mixed-sign arithmetic: int - u32 -> unsigned, then unsigned division.
            let n_bar = last_bar.wrapping_add(
                (sb.n_beat as u32).wrapping_sub(last_beat) / sb.n_beat_in_bar as u32,
            );
            if n_bar >= bar_number as u32 {
                result = ((bar_number as u32).wrapping_sub(last_bar))
                    .wrapping_mul(last_beat_in_bar)
                    .wrapping_mul(self.resolution() as u32);
                break;
            }
            last_bar = n_bar;
            last_beat = sb.n_beat as u32;
            last_beat_in_bar = sb.n_beat_in_bar as u32;
        }

        if bar_number as u32 > last_bar {
            result = ((bar_number as u32).wrapping_sub(last_bar))
                .wrapping_mul(last_beat_in_bar)
                .wrapping_mul(self.resolution() as u32);
        }
        result
    }

    pub fn bar_from_tick(&self, tick: u32) -> i32 {
        if tick == 0 {
            return 0;
        }
        let current_beat = self.beat_from_tick(tick) as i32;
        let mut last_beat: i32 = 0;
        let mut last_bar: i32 = 0;
        let mut beat_in_bar: i32 = 4;
        for sb in self.calculate_beats() {
            if sb.n_beat > current_beat {
                break;
            }
            last_bar += (sb.n_beat - last_beat) / beat_in_bar;
            last_beat = sb.n_beat;
            beat_in_bar = sb.n_beat_in_bar;
        }
        ((current_beat - last_beat) / beat_in_bar) + last_bar
    }

    pub fn bar_count(&self) -> i32 {
        let mut b_count = 0;
        let mut last_beat: i32 = 0;
        let mut last_beat_in_bar: i32 = 4;
        let mut temp_beat_count: i32 = 0;

        for sb in self.calculate_beats() {
            last_beat = sb.n_beat;
            if last_beat > 0 {
                b_count += (last_beat - temp_beat_count) / last_beat_in_bar;
            }
            temp_beat_count = last_beat;
            last_beat_in_bar = sb.n_beat_in_bar;
        }

        // events().last() — the golden ops only run on non-empty files.
        let beat_count = self
            .events()
            .last()
            .map(|e| self.beat_from_tick(e.tick) as i32)
            .unwrap_or(0);
        b_count += (beat_count - last_beat) / last_beat_in_bar;
        b_count
    }
}
