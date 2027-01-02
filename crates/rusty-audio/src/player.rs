//! Realtime karaoke player: a testable command state machine (PlayerCore)
//! plus a thin cpal wiring (`run_cpal`). The clock is the sample counter —
//! M4 reads `cursor_seconds()` for lyric sync.

use std::sync::{Arc, Mutex};

use rusty_core::MidiFile;

use crate::sequencer::Sequencer;
use crate::synth::Synth;

/// UI → player commands. NOT Clone/PartialEq/Debug: `LoadSong` carries a
/// MidiFile (no Debug on MidiFile — parser internals).
pub enum Command {
    Play,
    Pause,
    SeekMs(i64),
    SetBpmSpeed(i32),
    SetTranspose(i32),
    SetChannelMute(u8, bool),
    /// Swap the whole player to a new song without killing the audio thread
    /// or the cpal stream (M4 review I2: persistent thread reuse). Boxed:
    /// LoadedSong is much larger than the other variants (clippy).
    LoadSong(Box<LoadedSong>),
}

/// Everything the pump needs to swap the current song.
pub struct LoadedSong {
    pub midi: MidiFile,
    pub title: String,
    pub lyrics: String,
    pub cursor_ticks: Vec<i64>,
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
                // Clamp so every effective tempo stays positive: a non-positive
                // tempo makes time_from_tick non-monotonic and would corrupt
                // the schedule (reviewer finding I1 — the oracle-pinned
                // time.rs math itself must not be touched).
                let mut min_bpm = 120.0 + *speed as f32;
                for e in self.midi.tempo_events() {
                    min_bpm = min_bpm.min(e.bpm() + *speed as f32);
                }
                let speed = if min_bpm <= 0.0 {
                    let slack = min_bpm.abs() as i32 + 1;
                    speed + slack
                } else {
                    *speed
                };
                // Rebuild the schedule keeping the current TIME (not tick).
                let t = self.cursor as f64 / self.sample_rate as f64;
                self.sequencer = Sequencer::new(&self.midi, speed, self.sample_rate);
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
            // LoadSong is handled by the UI pump (needs a synth factory);
            // PlayerCore itself never sees it.
            Command::LoadSong(_) => {}
        }
    }

    /// Renders one block; dispatches due events at their exact sample offsets.
    /// Returns the cursor after this block. Paused → silence, cursor held.
    pub fn render_block(&mut self, left: &mut [f32], right: &mut [f32]) -> u64 {
        debug_assert_eq!(left.len(), right.len(), "render_block needs equal planar buffers");
        if !self.playing {
            left.fill(0.0);
            right.fill(0.0);
            return self.cursor;
        }
        // Owner report: after the song ends the elapsed time kept counting
        // past the total — cursor advanced with every silent callback block.
        // Clamp at the total and drop to paused when the song is over.
        let total = self.sequencer.total_samples();
        if self.cursor >= total {
            self.playing = false;
            left.fill(0.0);
            right.fill(0.0);
            return self.cursor;
        }
        let len = left.len() as u64;
        let end = (self.cursor + len).min(total);
        let mut pos = self.cursor;
        while let Some(i) = self.sequencer.next_event_index() {
            let (at, _) = self.sequencer.event(i);
            if at >= end {
                break;
            }
            let buf_pos = (pos - self.cursor) as usize;
            let offset = (at - pos) as usize;
            if offset > 0 {
                self.synth.render(
                    &mut left[buf_pos..buf_pos + offset],
                    &mut right[buf_pos..buf_pos + offset],
                );
                pos += offset as u64;
            }
            self.sequencer.dispatch(i, self.synth.as_mut());
        }
        let buf_pos = (pos - self.cursor) as usize;
        self.synth.render(&mut left[buf_pos..], &mut right[buf_pos..]);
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

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Read access to the owned MidiFile (UI recompute after bpm swap).
    pub fn midi_ref(&self) -> &MidiFile {
        &self.midi
    }

    /// Swaps the whole core to a new song using the provided synth (built by
    /// the pump's factory — the old core's synth is dropped with it).
    /// Auto-pauses; the caller sends Play. Holds the audio lock for the swap
    /// (one callback may drop out).
    pub fn swap_song(&mut self, synth: Box<dyn Synth>, midi: MidiFile) {
        *self = PlayerCore::new(synth, midi, self.sample_rate, self.sequencer.bpm_speed());
    }
}

/// Pick the output device + stream config.
///
/// WSLg evidence (M3, loopback measurement): the ALSA `default` device at
/// 48 kHz glitches — 28 silent gaps ≥30 ms in an 11 s song (PulseAudio
/// resampling into the 44.1 kHz RDPSink). The original HandyKaraoke/BASS
/// plays SMOOTHLY on this machine through PulseAudio directly at the RDPSink's
/// native 44.1 kHz — so prefer the ALSA `pulse` PCM at 44 100 Hz when present,
/// falling back to the default device otherwise. Fixed 200 ms buffer absorbs
/// WSLg callback jitter (measured up to ~50 ms). The caller must build its
/// PlayerCore with the returned rate BEFORE `run_cpal_with_config`.
pub fn pick_output() -> Result<(cpal::Device, cpal::StreamConfig, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait};

    let host = cpal::default_host();
    let mut device = host
        .default_output_device()
        .ok_or_else(|| "no default output device".to_string())?;
    let mut rate = 48_000u32;
    if let Ok(devices) = host.devices() {
        for d in devices {
            let name = d.name().unwrap_or_default();
            if name.eq_ignore_ascii_case("pulse") {
                device = d;
                rate = 44_100; // RDPSink native rate — no cross-rate resample
                break;
            }
        }
    }
    let supported = device
        .supported_output_configs()
        .map_err(|e| e.to_string())?
        .filter(|c| c.channels() == 2)
        .find(|c| c.min_sample_rate().0 <= rate && rate <= c.max_sample_rate().0)
        .or_else(|| {
            device
                .supported_output_configs()
                .ok()?
                .find(|c| c.channels() == 2)
        })
        .ok_or_else(|| "no stereo output config".to_string())?;
    let rate = rate.clamp(supported.min_sample_rate().0, supported.max_sample_rate().0);
    let mut config: cpal::StreamConfig = supported.with_sample_rate(cpal::SampleRate(rate)).config();
    // Fixed buffer absorbs WSLg callback jitter (~50 ms measured). Default
    // 200 ms: re-measured after the render-anchor fix — 12 s monitor capture
    // shows ZERO silent gaps ≥30 ms AND a rock-steady PA buffer latency
    // (199.5 ms every poll), while 1000 ms wobbled ±90 ms and made the
    // audio feel unsteady (owner report "เสียงไม่แน่น"). It also cuts the
    // clock lead from ~1.25 s to ~0.39 s.
    // RUSTYKARAOKE_BUFFER_MS overrides (ms per callback block) for tuning.
    let buffer_ms: u32 = std::env::var("RUSTYKARAOKE_BUFFER_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let frames = rate / 1000 * buffer_ms.max(20);
    config.buffer_size = cpal::BufferSize::Fixed(frames);
    Ok((device, config, rate))
}

/// The ALSA ring duration (ms) of a config built by `pick_output` — part of
/// the UI clock lead (see rusty-ui playback snapshot docs).
pub fn ring_ms(config: &cpal::StreamConfig, rate: u32) -> f64 {
    match config.buffer_size {
        cpal::BufferSize::Fixed(f) => f as f64 / rate as f64 * 1000.0,
        _ => 0.0,
    }
}

/// Convenience wrapper: `pick_output()` then `run_cpal_with_config`. NOTE the
/// PlayerCore must already have been built with `pick_output()`'s rate.
pub fn run_cpal(player: Arc<Mutex<PlayerCore>>) -> Result<cpal::Stream, String> {
    let (device, config, _) = pick_output()?;
    run_cpal_with_config(player, device, config)
}

/// Thin cpal wiring: callback renders into PlayerCore behind a Mutex.
/// Commands arrive via `PlayerCore::apply` from any thread. The PlayerCore
/// must have been built with `config.sample_rate` (use `pick_output()` first).
pub fn run_cpal_with_config(
    player: Arc<Mutex<PlayerCore>>,
    device: cpal::Device,
    config: cpal::StreamConfig,
) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, StreamTrait};

    let err_fn = move |e| eprintln!("cpal stream error: {e}");
    // Reusable per-callback scratch buffers (cpal output is INTERLEAVED
    // [L0,R0,L1,R1,…]; render into planar scratch, then de-interleave).
    let mut scratch_l: Vec<f32> = Vec::new();
    let mut scratch_r: Vec<f32> = Vec::new();
    let stream = device
        .build_output_stream(
            &config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let channels = config.channels as usize;
                if channels != 2 {
                    out.fill(0.0);
                    return;
                }
                let frames = out.len() / 2;
                scratch_l.clear();
                scratch_r.clear();
                scratch_l.resize(frames, 0.0);
                scratch_r.resize(frames, 0.0);
                let mut player = match player.try_lock() {
                    Ok(p) => p,
                    Err(_) => {
                        out.fill(0.0);
                        return;
                    }
                };
                player.render_block(&mut scratch_l, &mut scratch_r);
                for (frame, (l, r)) in
                    out.as_chunks_mut::<2>().0.iter_mut().zip(scratch_l.iter().zip(scratch_r.iter()))
                {
                    frame[0] = *l;
                    frame[1] = *r;
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
