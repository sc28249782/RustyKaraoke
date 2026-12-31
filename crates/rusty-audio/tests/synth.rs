//! M3 Task 2: Synth trait contract (via MockSynth) + RustySynthBackend wiring.

use rusty_audio::synth::{MockSynth, Synth};

#[test]
fn mock_synth_records_calls_in_order() {
    let mut mock = MockSynth::new();
    mock.note_on(0, 60, 100);
    mock.note_off(0, 60, 0);
    mock.control_change(0, 7, 100);
    mock.program_change(0, 5);
    mock.pitch_bend(0, 8192);
    mock.note_off_all(3, true);
    mock.reset();
    let (mut left, mut right) = ([0.0f32; 16], [0.0f32; 16]);
    mock.render(&mut left, &mut right);

    let log = mock.log();
    let kinds: Vec<&str> = log.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        vec![
            "note_on",
            "note_off",
            "control_change",
            "program_change",
            "pitch_bend",
            "note_off_all",
            "reset",
            "render",
        ]
    );
    assert_eq!(log[0].channel, Some(0));
    assert_eq!(log[0].key, Some(60));
    assert_eq!(log[0].value, Some(100));
    assert_eq!(log[4].value, Some(8192), "pitch bend carries 14-bit value");
    assert_eq!(log[6].kind, "reset");
    // render call logged, buffers untouched by the mock
    assert!(left.iter().all(|&v| v == 0.0));
}

#[test]
fn mock_synth_render_records_count_and_touches_nothing() {
    let mut mock = MockSynth::new();
    let (mut left, mut right) = ([1.0f32; 8], [1.0f32; 8]);
    mock.render(&mut left, &mut right);
    assert_eq!(mock.render_calls(), 1);
    assert_eq!(left, [1.0f32; 8], "mock must not touch buffers");
}

#[test]
fn rusty_backend_constructs_with_real_sf2_when_available() {
    // Smoke only when the owner's SF2 is available (RUSTYKARAOKE_SF2);
    // skips silently otherwise so WSLg-less runs stay green.
    let Some(sf2) = std::env::var("RUSTYKARAOKE_SF2").ok() else {
        eprintln!("RUSTYKARAOKE_SF2 not set — skipping backend construction smoke");
        return;
    };
    let backend = rusty_audio::synth::RustySynthBackend::new(std::path::Path::new(&sf2), 48_000);
    assert!(backend.is_ok(), "expected to load {sf2}");
    let mut backend = backend.unwrap();
    backend.note_on(0, 60, 100);
    let mut left = vec![0.0f32; 4800];
    let mut right = vec![0.0f32; 4800];
    backend.render(&mut left, &mut right);
    let energy: f32 = left.iter().map(|v| v.abs()).sum();
    assert!(energy > 0.0, "a note must produce non-silent samples");
}
