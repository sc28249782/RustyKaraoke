//! Probe: does the Thai raster path actually produce visible pixels?
//! Owner reported the lyric canvas shows only a small yellow box (no text).

use std::sync::Arc;

use cosmic_text::{Align, Attrs, Buffer, Family, Metrics, Shaping, SwashCache};
use rusty_ui::lyric_canvas::{paint_swash_line_for_probe, raster_stats_for_probe};

fn raster_with(shaping: Shaping, text: &str) -> (usize, usize, usize) {
    let mut font_system = cosmic_text::FontSystem::new();
    font_system
        .db_mut()
        .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
            KANIT.to_vec(),
        )));
    let mut swash = SwashCache::new();
    let size = egui::vec2(400.0, 60.0);
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(34.0, 44.0));
    buffer.set_size(Some(size.x), Some(size.y + 8.0));
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("Kanit")),
        shaping,
        Some(Align::Left),
    );
    buffer.shape_until_scroll(&mut font_system, true);
    let glyphs: usize = buffer.layout_runs().map(|r| r.glyphs.len()).sum();
    let img = paint_swash_line_for_probe(
        &mut buffer,
        &mut font_system,
        &mut swash,
        size,
        2.0,
        egui::Color32::WHITE,
    );
    let inked = img
        .pixels()
        .iter()
        .filter(|c| c.a() > 0)
        .count();
    (glyphs, inked, img.pixels().len())
}

const KANIT: &[u8] = include_bytes!("../assets/fonts/Kanit-Regular.ttf");

#[test]
fn thai_text_rasters_into_pixels() {
    let stats = rusty_ui::lyric_canvas::raster_stats_for_probe("ผู้ชายวางวาเลิ้บ", Shaping::Basic);
    for (i, s) in stats.iter().enumerate() {
        println!("glyph {i}: ok={} x={} y={} w={} h={}", s.0, s.1, s.2, s.3, s.4);
    }
    let text = "ผู้ชายวางวาเลิ้บ"; // the currently playing song title
    let (g_basic, i_basic, total) = raster_with(Shaping::Basic, text);
    let (g_adv, i_adv, _) = raster_with(Shaping::Advanced, text);
    println!(
        "basic: glyphs={g_basic} inked={i_basic}/{total}; advanced: glyphs={g_adv} inked={i_adv}/{total}"
    );
    assert!(g_basic > 0, "no glyphs shaped (basic)");
    assert!(g_adv > 0, "no glyphs shaped (advanced)");
    assert!(i_basic > 0, "basic raster produced no inked pixels");
    assert!(i_adv > 0, "advanced raster produced no inked pixels");
}
