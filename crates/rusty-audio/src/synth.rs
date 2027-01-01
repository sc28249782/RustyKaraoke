//! Synth abstraction: the sequencer dispatches MIDI channel events into any
//! backend; `RustySynthBackend` wraps the rustysynth SF2 synthesizer.

use std::path::Path;

/// A rendering synthesizer. All methods operate on MIDI channel numbers 0-15
/// (9 = GM drums). `render` fills one block of interleaved-free (separate)
/// stereo buffers.
pub trait Synth: Send {
    fn note_on(&mut self, channel: u8, key: u8, velocity: u8);
    fn note_off(&mut self, channel: u8, key: u8, velocity: u8);
    fn control_change(&mut self, channel: u8, controller: u8, value: u8);
    fn program_change(&mut self, channel: u8, program: u8);
    /// 14-bit pitch bend, center = 8192.
    fn pitch_bend(&mut self, channel: u8, value: i32);
    /// Stop every sounding note of one channel (immediate = no release tail).
    fn note_off_all(&mut self, channel: u8, immediate: bool);
    fn reset(&mut self);
    fn render(&mut self, left: &mut [f32], right: &mut [f32]);
}

/// Test double: records every call; render touches nothing.
#[derive(Default)]
pub struct MockSynth {
    log: Vec<MockCall>,
    render_calls: usize,
}

#[derive(Debug, Clone)]
pub struct MockCall {
    pub kind: &'static str,
    pub channel: Option<u8>,
    pub key: Option<u8>,
    pub value: Option<i32>,
}

impl MockSynth {
    pub fn new() -> MockSynth {
        MockSynth::default()
    }

    pub fn log(&self) -> &[MockCall] {
        &self.log
    }

    pub fn render_calls(&self) -> usize {
        self.render_calls
    }

    fn push(&mut self, kind: &'static str, channel: u8, key: Option<u8>, value: Option<i32>) {
        self.log.push(MockCall { kind, channel: Some(channel), key, value });
    }
}

impl Synth for MockSynth {
    fn note_on(&mut self, channel: u8, key: u8, velocity: u8) {
        self.push("note_on", channel, Some(key), Some(velocity as i32));
    }
    fn note_off(&mut self, channel: u8, key: u8, velocity: u8) {
        self.push("note_off", channel, Some(key), Some(velocity as i32));
    }
    fn control_change(&mut self, channel: u8, controller: u8, value: u8) {
        self.push("control_change", channel, Some(controller), Some(value as i32));
    }
    fn program_change(&mut self, channel: u8, program: u8) {
        self.push("program_change", channel, Some(program), None);
    }
    fn pitch_bend(&mut self, channel: u8, value: i32) {
        self.push("pitch_bend", channel, None, Some(value));
    }
    fn note_off_all(&mut self, channel: u8, immediate: bool) {
        self.push("note_off_all", channel, None, Some(immediate as i32));
    }
    fn reset(&mut self) {
        self.log.push(MockCall { kind: "reset", channel: None, key: None, value: None });
    }
    fn render(&mut self, _left: &mut [f32], _right: &mut [f32]) {
        self.render_calls += 1;
        self.log.push(MockCall { kind: "render", channel: None, key: None, value: None });
    }
}

/// rustysynth-backed real synth.
pub struct RustySynthBackend {
    synth: rustysynth::Synthesizer,
}

impl RustySynthBackend {
    pub fn new(soundfont_path: &Path, sample_rate: u32) -> Result<RustySynthBackend, String> {
        let mut file = std::fs::File::open(soundfont_path)
            .map_err(|e| format!("open {}: {e}", soundfont_path.display()))?;
        let font =
            rustysynth::SoundFont::new(&mut file).map_err(|e| format!("load soundfont: {e}"))?;
        let settings = rustysynth::SynthesizerSettings::new(sample_rate as i32);
        let synth = rustysynth::Synthesizer::new(&std::sync::Arc::new(font), &settings)
            .map_err(|e| format!("create synthesizer: {e}"))?;
        Ok(RustySynthBackend { synth })
    }
}

impl Synth for RustySynthBackend {
    fn note_on(&mut self, channel: u8, key: u8, velocity: u8) {
        self.synth.note_on(channel as i32, key as i32, velocity as i32);
    }
    fn note_off(&mut self, channel: u8, key: u8, velocity: u8) {
        self.synth.note_off(channel as i32, key as i32);
        let _ = velocity; // rustysynth's note_off takes no velocity
    }
    fn control_change(&mut self, channel: u8, controller: u8, value: u8) {
        self.synth.process_midi_message(channel as i32, 0xB0, controller as i32, value as i32);
    }
    fn program_change(&mut self, channel: u8, program: u8) {
        self.synth.process_midi_message(channel as i32, 0xC0, program as i32, 0);
    }
    fn pitch_bend(&mut self, channel: u8, value: i32) {
        let v = value.clamp(0, 16_383);
        self.synth
            .process_midi_message(channel as i32, 0xE0, v & 0x7F, (v >> 7) & 0x7F);
    }
    fn note_off_all(&mut self, channel: u8, immediate: bool) {
        self.synth.note_off_all_channel(channel as i32, immediate);
    }
    fn reset(&mut self) {
        self.synth.reset();
    }
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.synth.render(left, right);
    }
}
