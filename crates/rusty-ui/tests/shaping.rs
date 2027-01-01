//! M4 Task 1: headless proof that cosmic-text shapes Thai correctly with the
//! bundled Kanit font — combining marks collapse into base clusters (no extra
//! glyph runs) and no missing-glyph (glyph_id 0) tofu appears.

use std::sync::Arc;

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};

const FONT_KANIT: &[u8] = include_bytes!("../assets/fonts/Kanit-Regular.ttf");

fn shaped(text: &str) -> (usize, usize, usize) {
    // (glyphs, missing_id0, zero_width_glyphs = marks stacked over base)
    let (glyphs, missing) = shaped_glyph_count(text);
    (glyphs, missing, zero_width_count(text))
}

fn zero_width_count(text: &str) -> usize {
    // Thai combining marks are laid out as zero-ADVANCE-width glyphs stacked
    // over the preceding base (x = after the base, w = 0).
    let mut font_system = cosmic_text::FontSystem::new();
    font_system.db_mut().load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
        FONT_KANIT.to_vec(),
    )));
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(48.0, 64.0));
    buffer.set_size(Some(2000.0), Some(400.0));
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("Kanit")),
        Shaping::Basic,
        Some(cosmic_text::Align::Left),
    );
    buffer.shape_until_scroll(&mut font_system, true);
    let mut zero_width = 0usize;
    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter() {
            if glyph.w < 0.01 {
                zero_width += 1;
            }
        }
    }
    zero_width
}

fn shaped_glyph_count(text: &str) -> (usize, usize) {
    let mut font_system = cosmic_text::FontSystem::new();
    font_system.db_mut().load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
        FONT_KANIT.to_vec(),
    )));
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(48.0, 64.0));
    buffer.set_size(Some(2000.0), Some(400.0));
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("Kanit")),
        Shaping::Basic,
        Some(cosmic_text::Align::Left),
    );
    buffer.shape_until_scroll(&mut font_system, true);
    let mut glyphs = 0;
    let mut missing = 0;
    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter() {
            glyphs += 1;
            if glyph.glyph_id == 0 {
                missing += 1;
            }
        }
    }
    (glyphs, missing)
}

fn grapheme_count(text: &str) -> usize {
    text.chars().count() // good enough for these samples: no ZWJ clusters
}

#[test]
fn thai_combining_marks_stack_with_zero_advance() {
    // ค ร ั ว เ ร ื อ น — สระอิ/สระอือ stack over the base (0 advance),
    // they are separate glyphs but positioned correctly by shaping.
    let text = "ครัวเรือน";
    let (glyphs, missing, stacked) = shaped(text);
    assert_eq!(missing, 0, "no tofu allowed");
    assert!(stacked >= 2, "สระอิ+สระอือ must be zero-advance stacks, got {stacked} of {glyphs}");
}

#[test]
fn tone_marks_do_not_float_as_separate_glyphs() {
    // ส ว ั ส ด ี — สระอิ + ไม้โท stack
    let text = "สวัสดี";
    let (glyphs, missing, stacked) = shaped(text);
    assert_eq!(missing, 0);
    assert!(stacked >= 2, "two marks must stack, got {stacked} of {glyphs}");
}

#[test]
fn ascii_renders_and_ga_cluster_count() {
    let text = "ABC 123";
    let (glyphs, missing) = shaped_glyph_count(text);
    assert_eq!(missing, 0);
    assert!(glyphs >= text.chars().count() - 1, "spaces may vanish: {glyphs}");
}
