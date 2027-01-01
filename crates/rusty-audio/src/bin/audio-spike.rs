//! M3 Task 1 spike: enumerate cpal hosts/devices, play a 440 Hz sine for 2 s
//! on the default output, and report callback buffer size + jitter.
//!
//! Usage: audio-spike [seconds]

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

fn main() {
    let secs: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);

    for host_id in cpal::available_hosts() {
        let Ok(host) = cpal::host_from_id(host_id) else {
            println!("host {host_id:?}: unavailable");
            continue;
        };
        println!("host {host_id:?}: ");
        let Ok(devices) = host.devices() else { continue };
        for dev in devices {
            let is_default = host
                .default_output_device()
                .map(|d| d.name().unwrap_or_default() == dev.name().unwrap_or_default())
                .unwrap_or(false);
            println!("  device {:?} (default_out={is_default})", dev.name().unwrap_or_default());
        }
        if let Some(d) = host.default_output_device() {
            println!("  default output: {:?} configs:", d.name().unwrap_or_default());
            let Ok(configs) = d.supported_output_configs() else { continue };
            for cfg in configs {
                println!(
                    "    {}-{} Hz, {} ch, {:?}",
                    cfg.min_sample_rate().0,
                    cfg.max_sample_rate().0,
                    cfg.channels(),
                    cfg.buffer_size()
                );
            }
        }
    }

    // Play through the default host's default output.
    let host = cpal::default_host();
    let device = match host.default_output_device() {
        Some(d) => d,
        None => {
            eprintln!("NO default output device — record this in the spike doc");
            std::process::exit(1);
        }
    };
    println!("playing sine on: {:?}", device.name().unwrap_or_default());

    // Pick a realistic stereo config near 48 kHz (the "max" range bound gave
    // absurd 768000 Hz / 32 ch on the ALSA↔Pulse bridge).
    let supported = device
        .supported_output_configs()
        .expect("configs")
        .filter(|c| c.channels() == 2)
        .min_by_key(|c| {
            c.max_sample_rate()
                .0
                .abs_diff(48_000)
                .min(c.min_sample_rate().0.abs_diff(48_000))
        })
        .expect("at least one stereo output config");
    let target = cpal::SampleRate(48_000.min(supported.max_sample_rate().0).max(supported.min_sample_rate().0));
    let mut config: cpal::StreamConfig = supported.with_sample_rate(target).config();
    // RUSTYKARAOKE_BUFFER_MS overrides the callback block size (ms) for tuning.
    let buffer_ms: u32 = std::env::var("RUSTYKARAOKE_BUFFER_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    config.buffer_size = cpal::BufferSize::Fixed(target.0 / 1000 * buffer_ms.max(20));
    let sample_rate = config.sample_rate.0;
    let channels = config.channels as usize;
    println!("using: {} Hz, {} ch, {:?}", sample_rate, channels, config.buffer_size);

    let start = Instant::now();
    let freq = 440.0_f32;
    let phase_inc = 2.0 * PI * freq / sample_rate as f32;
    let mut phase = 0.0_f32;
    let samples_played = std::sync::Arc::new(AtomicU64::new(0));
    let played_in_cb = samples_played.clone();

    let err_fn = |e| eprintln!("stream error: {e}");
    let (cb_len_tx, cb_len_rx) = std::sync::mpsc::channel::<(usize, Duration)>();

    let stream = device
        .build_output_stream(
            &config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                cb_len_tx
                    .send((out.len(), start.elapsed()))
                    .ok();
                for frame in out.chunks_mut(channels) {
                    phase += phase_inc;
                    if phase > 2.0 * PI {
                        phase -= 2.0 * PI;
                    }
                    let s = 0.3 * phase.sin();
                    for v in frame.iter_mut() {
                        *v = s;
                    }
                }
                played_in_cb.fetch_add((out.len() / channels) as u64, std::sync::atomic::Ordering::Relaxed);
            },
            err_fn,
            None,
        )
        .expect("build stream");
    stream.play().expect("play");

    std::thread::sleep(Duration::from_secs(secs));
    drop(stream);

    // Jitter report: callback sizes + spacing.
    let mut sizes = VecDeque::new();
    let mut prev: Option<Duration> = None;
    let mut min_gap = Duration::MAX;
    let mut max_gap = Duration::ZERO;
    while let Ok((len, at)) = cb_len_rx.try_recv() {
        if let Some(p) = prev {
            let gap = at - p;
            min_gap = min_gap.min(gap);
            max_gap = max_gap.max(gap);
        }
        prev = Some(at);
        sizes.push_back((len, at));
    }
    println!(
        "played {} samples in {:?}; callbacks={}; callback_len={} frames; gap_min={:?} gap_max={:?}",
        samples_played.load(std::sync::atomic::Ordering::Relaxed),
        start.elapsed(),
        sizes.len(),
        sizes.front().map(|(l, _)| *l / channels).unwrap_or(0),
        if min_gap == Duration::MAX { Duration::ZERO } else { min_gap },
        max_gap,
    );
}
