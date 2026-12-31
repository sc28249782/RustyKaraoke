//! M1 Task 6: tick/time math — bit-exact f32 compare against the golden oracle.

#[path = "golden_runner.rs"]
mod golden_runner;

use golden_runner::{fixtures_dir, for_each_case};
use rusty_core::read_midi;
use std::path::Path;

fn parse_hexbits(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).expect("hexbits")
}

#[test]
fn time_and_tick_conversions_match_oracle() {
    let mut checked = 0;
    for_each_case(|fixture, op, golden_line| {
        let kind = op["op"].as_str().unwrap_or("");
        if !matches!(
            kind,
            "timeFromTick"
                | "tickFromTime"
                | "tickFromTimeMs"
                | "beatFromTick"
                | "tickFromBeat"
                | "tickFromBar"
                | "barFromTick"
                | "barCount"
        ) {
            return;
        }
        checked += 1;
        let mf = read_midi(Path::new(op["file"].as_str().unwrap()), false).expect("valid fixture");
        let golden: serde_json::Value = serde_json::from_str(golden_line).unwrap();
        let speed = op["bpmSpeed"].as_i64().unwrap_or(0) as i32;
        let actual: serde_json::Value = match kind {
            "timeFromTick" => {
                let t = mf.time_from_tick(op["tick"].as_i64().unwrap() as u32, speed);
                serde_json::json!({ "time_hexbits": format!("0x{:08x}", t.to_bits()) })
            }
            "tickFromTime" => serde_json::json!({
                "tick": mf.tick_from_time(op["time_s"].as_f64().unwrap() as f32, speed)
            }),
            "tickFromTimeMs" => serde_json::json!({
                "tick": mf.tick_from_time_ms(op["time_ms"].as_i64().unwrap(), speed)
            }),
            "beatFromTick" => {
                let b = mf.beat_from_tick(op["tick"].as_i64().unwrap() as u32);
                serde_json::json!({ "beat_hexbits": format!("0x{:08x}", b.to_bits()) })
            }
            "tickFromBeat" => serde_json::json!({
                "tick": mf.tick_from_beat(op["beat"].as_f64().unwrap() as f32)
            }),
            "tickFromBar" => serde_json::json!({
                "tick": mf.tick_from_bar(op["bar"].as_i64().unwrap() as i32)
            }),
            "barFromTick" => serde_json::json!({
                "bar": mf.bar_from_tick(op["tick"].as_i64().unwrap() as u32)
            }),
            "barCount" => serde_json::json!({ "bars": mf.bar_count() }),
            _ => unreachable!(),
        };
        // The harness may emit {"error":"no-events"} for bar ops on files with
        // no events; the Rust port cannot be called there — skip those.
        if golden.get("error").is_some() {
            return;
        }
        assert_eq!(
            serde_json::to_string(&actual).unwrap(),
            golden_line,
            "fixture {fixture} op {kind} mismatch"
        );
    });
    assert!(checked >= 200, "expected many time ops, got {checked}");
}

#[test]
fn smpte_division_time() {
    let mf = read_midi(&fixtures_dir().join("smpte.mid"), false).unwrap();
    assert_eq!(mf.division_type() as i32, -30);
    assert_eq!(mf.resolution(), 30);
    // tick 30 / (res 30 * fps 30) = 1/30 s = 0x3eaaaaab
    let t = mf.time_from_tick(30, 0);
    assert_eq!(t, 30.0f32 / (30.0f64 * 30.0) as f32);
}

#[test]
fn malformed_files_are_err_for_time_ops_too() {
    for name in ["empty.mid", "truncated.mid"] {
        assert!(read_midi(&fixtures_dir().join(name), false).is_err());
    }
}
