//! Realtime karaoke player: a testable command state machine (PlayerCore)
//! plus a thin cpal wiring (`run_cpal`). The clock is the sample counter —
//! M4 reads `cursor_seconds()` for lyric sync.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusty_core::MidiFile;

use crate::sequencer::Sequencer;
use crate::synth::Synth;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Play,
    Pause,
    SeekMs(i64),
    SetBpmSpeed(i32),
    SetTranspose(i32),
    SetChannelMute(u8, bool),
}

pub struct PlayerCore {
    synth: Box<dyn Synth>,
    midi: MidiFile,
    sample_rate: u32,
    sequencer: Sequencer,
    cursor: u64,
    playing: bool,
    cut_count: u64,
}

impl PlayerCore {
    pub fn new(synth: Box<dyn Synth>, midi: MidiFile, sample_rate: u32, bpm_speed: i32) -> PlayerCore {
        let sequencer = Sequencer::new(&midi, bpm_speed, sample_rate);
        PlayerCore {
            synth,
            midi,
            sample_rate,
            sequencer,
            cursor: 0,
            playing: false,
            cut_count: 0,
        }
    }

    pub fn apply(&mut self, cmd: &Command) {
        match cmd {
            Command::Play => self.playing = true,
            Command::Pause => self.playing = false,
            Command::SeekMs(ms) => {
                let target = ((*ms as f64 / 1000.0) * self.sample_rate as f64).round() as i64;
                self.cursor = target.clamp(0, self.sequencer.total_samples() as i64) as u64;
                // Seek cuts everything sounding on all 16 channels.
                for ch in 0..16u8 {
                    self.synth.note_off_all(ch, true);
                }
                self.cut_count += 16;
                self.sequencer.rewind_to_sample(self.cursor);
            }
            Command::SetBpmSpeed(speed) => {
                // Rebuild the schedule keeping the current TIME (not tick).
                let t = self.cursor as f64 / self.sample_rate as f64;
                self.sequencer = Sequencer::new(&self.midi.clone(), *speed, self.sample_rate);
                self.sequencer.rewind_to_sample((t * self.sample_rate as f64).round() as u64);
                // stop anything sounding: tempo jump leaves tails wrong
                for ch in 0..16u8 {
                    self.synth.note_off_all(ch, false);
                }
            }
            Command::SetTranspose(t) => self.sequencer.set_transpose(*t),
            Command::SetChannelMute(ch, muted) => {
                self.sequencer.set_channel_mute(*ch, *muted);
                if *muted {
                    self.synth.note_off_all(*ch, false);
                }
            }
        }
    }

    /// Renders one block; dispatches due events at their exact sample offsets.
    /// Returns the cursor after this block. Paused → silence, cursor held.
    pub fn render_block(&mut self, left: &mut [f32], right: &mut [f32]) -> u64 {
        if !self.playing {
            left.fill(0.0);
            right.fill(0.0);
            return self.cursor;
        }
        let len = left.len() as u64;
        let end = self.cursor + len;
        let mut pos = self.cursor;
        while let Some(i) = self.sequencer.next_event_index() {
            let (at, _) = self.sequencer.event(i);
            if at >= end {
                break;
            }
            let offset = (at - pos) as usize;
            if offset > 0 {
                self.synth.render(&mut left[..offset], &mut right[..offset]);
                pos += offset as u64;
            }
            self.sequencer.dispatch(i, at, self.synth.as_mut());
        }
        let remaining = (end - pos) as usize;
        self.synth.render(&mut left[..remaining], &mut right[..remaining]);
        self.cursor = end;
        self.cursor
    }

    pub fn cursor_samples(&self) -> u64 {
        self.cursor
    }

    pub fn cursor_seconds(&self) -> f64 {
        self.cursor as f64 / self.sample_rate as f64
    }

    pub fn total_seconds(&self) -> f64 {
        self.sequencer.total_samples() as f64 / self.sample_rate as f64
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn finished(&self) -> bool {
        self.cursor >= self.sequencer.total_samples()
    }

    /// Number of channels cut by seeks (test observation).
    pub fn cut_count(&self) -> u64 {
        self.cut_count
    }

    pub fn transpose(&self) -> i32 {
        self.sequencer.transpose()
    }

    pub fn bpm_speed(&self) -> i32 {
        self.sequencer.bpm_speed()
    }

    pub fn is_muted(&self, channel: u8) -> bool {
        self.sequencer.is_muted(channel)
    }
}

/// The output rate Task 4 chose (spike: 48 kHz stereo); the CLI builds its
/// PlayerCore with this BEFORE run_cpal so synth and device agree.
pub fn preferred_output_rate() -> u32 {
    48_000
}

/// Thin cpal wiring: default output device, stereo near-48k (spike decision),
/// callback renders into PlayerCore behind a Mutex. Commands arrive via
/// `PlayerCore::apply` from any thread.
pub fn run_cpal(player: Arc<Mutex<PlayerCore>>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "no default output device".to_string())?;
    let supported = device
        .supported_output_configs()
        .map_err(|e| e.to_string())?
        .filter(|c| c.channels() == 2)
        .min_by_key(|c| {
            c.max_sample_rate()
                .0
                .abs_diff(48_000)
                .min(c.min_sample_rate().0.abs_diff(48_000))
        })
        .ok_or_else(|| "no stereo output config".to_string())?;
    let rate = 48_000u32.clamp(supported.min_sample_rate().0, supported.max_sample_rate().0);
    let config: cpal::StreamConfig = supported.with_sample_rate(cpal::SampleRate(rate)).config();

    // The device rate must match the synth/sequencer rate: rebuild the player
    // core lazily on first callback if the caller built it with another rate
    // — instead, require the caller to have used run_cpal's rate (documented).
    let err_fn = move |e| eprintln!("cpal stream error: {e}");
    let stream = device
        .build_output_stream(
            &config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut player = match player.try_lock() {
                    Ok(p) => p,
                    Err(_) => {
                        out.fill(0.0);
                        return;
                    }
                };
                let channels = config.channels as usize;
                if channels == 2 {
                    let half = out.len() / 2;
                    let (l, r) = out.split_at_mut(half);
                    player.render_block(l, r);
                } else {
                    out.fill(0.0);
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
