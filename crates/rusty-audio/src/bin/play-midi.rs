//! M3 Task 5: headless karaoke player.
//!
//! Usage:
//!   play-midi --soundfont <sf2> [--transpose N] [--bpm-speed N] [--mute-ch CH]... <file.mid>
//!
//! Keys (press Enter after each): space=pause/resume, +/= bpm +5, - bpm -5,
//! t/T transpose ±1, m CH toggle mute, s MS seek, q quit.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusty_audio::player::{pick_output, Command, PlayerCore};
use rusty_audio::synth::RustySynthBackend;

fn parse_args() -> Result<(PathBuf, Vec<(String, String)>), String> {
    let mut sf2: Option<String> = None;
    let mut rest: Vec<String> = Vec::new();
    let mut opts: Vec<(String, String)> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--soundfont" => sf2 = Some(args.next().ok_or("--soundfont needs a path")?),
            "--transpose" | "--bpm-speed" | "--mute-ch" => {
                let v = args.next().ok_or(format!("{a} needs a value"))?;
                opts.push((a, v));
            }
            _ => rest.push(a),
        }
    }
    let sf2 = sf2.ok_or("missing --soundfont <sf2>")?;
    if rest.len() != 1 {
        return Err("exactly one <file.mid> required".into());
    }
    Ok((PathBuf::from(sf2), opts.into_iter().chain(std::iter::once(("--file".into(), rest[0].clone()))).collect()))
}

fn main() {
    let (sf2, opts) = match parse_args() {
        Ok(x) => x,
        Err(e) => {
            eprintln!("usage: play-midi --soundfont <sf2> [--transpose N] [--bpm-speed N] [--mute-ch CH]... <file.mid>\nerror: {e}");
            std::process::exit(2);
        }
    };

    let file = opts.iter().find(|(k, _)| k == "--file").map(|(_, v)| v.clone()).unwrap();
    let midi = match rusty_core::read_midi(Path::new(&file), false) {
        Ok(m) => m,
        Err(_) => {
            eprintln!("cannot parse {file}");
            std::process::exit(1);
        }
    };

    let bpm_speed: i32 = opts.iter().find(|(k, _)| k == "--bpm-speed").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let transpose: i32 = opts.iter().find(|(k, _)| k == "--transpose").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mutes: Vec<u8> = opts
        .iter()
        .filter(|(k, _)| k == "--mute-ch")
        .filter_map(|(_, v)| v.parse().ok())
        .collect();

    let (_device, _config, rate) = match pick_output() {
        Ok(x) => x,
        Err(e) => {
            eprintln!("audio: {e}");
            std::process::exit(1);
        }
    };
    let synth = match RustySynthBackend::new(Path::new(&sf2), rate) {
        Ok(s) => Box::new(s) as Box<dyn rusty_audio::synth::Synth>,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let mut player = PlayerCore::new(synth, midi, rate, bpm_speed);
    player.apply(&Command::SetTranspose(transpose));
    for ch in mutes {
        player.apply(&Command::SetChannelMute(ch, true));
    }
    player.apply(&Command::Play);

    let player = Arc::new(Mutex::new(player));
    let _stream = match rusty_audio::player::run_cpal(player.clone()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("audio: {e}");
            std::process::exit(1);
        }
    };

    // Keep the stream alive; interactive command loop on stdin.
    let stdin = std::io::stdin();
    let mut quit = false;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        let cmd = match line {
            "" | " " => Some(Command::Pause),
            "space" => Some(Command::Pause),
            "+" | "=" => Some(Command::SetBpmSpeed(player.lock().unwrap().bpm_speed() + 5)),
            "-" => Some(Command::SetBpmSpeed(player.lock().unwrap().bpm_speed() - 5)),
            "t" => Some(Command::SetTranspose(player.lock().unwrap().transpose() + 1)),
            "T" => Some(Command::SetTranspose(player.lock().unwrap().transpose() - 1)),
            "q" | "quit" => {
                quit = true;
                break;
            }
            s if s.starts_with('m') => {
                let ch: u8 = s[1..].trim().parse().unwrap_or(u8::MAX);
                if ch < 16 {
                    let muted = player.lock().unwrap().is_muted(ch);
                    Some(Command::SetChannelMute(ch, !muted))
                } else {
                    None
                }
            }
            s if s.starts_with('s') => s[1..]
                .trim()
                .parse::<i64>()
                .ok()
                .map(Command::SeekMs),
            _ => None,
        };
        if let Some(c) = cmd {
            let mut p = player.lock().unwrap();
            if matches!(c, Command::Pause) {
                // toggle pause, not just pause
                let playing = p.is_playing();
                if playing {
                    p.apply(&Command::Pause);
                    println!("paused @ {:.2}s", p.cursor_seconds());
                } else {
                    p.apply(&Command::Play);
                    println!("playing @ {:.2}s", p.cursor_seconds());
                }
                continue;
            }
            p.apply(&c);
            println!("ok: command applied @ {:.2}s", p.cursor_seconds());
        }
        if player.lock().unwrap().finished() {
            println!("done");
            quit = true;
            break;
        }
    }
    // stdin EOF (e.g. a background spawn with no console): keep playing to
    // completion instead of cutting the song off, reporting position once a
    // second (plan Task 5 interface).
    if !quit {
        let mut last_reported = 0.0f64;
        while !player.lock().unwrap().finished() {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let p = player.lock().unwrap();
            if p.cursor_seconds() - last_reported >= 1.0 {
                println!("position: {:.1}s / {:.1}s", p.cursor_seconds(), p.total_seconds());
                last_reported = p.cursor_seconds();
            }
        }
        println!("done");
    }
    // Skip the cpal Stream drop: it hangs on WSLg teardown; process exit
    // closes the audio connection cleanly instead.
    std::process::exit(0);
}
