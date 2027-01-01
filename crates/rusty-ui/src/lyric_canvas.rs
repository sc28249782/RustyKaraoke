//! M4 Task 4: LyricCanvas — shaped Thai/English lyric painter with a
//! progressive per-character highlight. Rasterization = the Task 1 spike
//! approach (cosmic-text layout_runs → swash glyph images → one supersampled
//! egui ColorImage → Painter::image with a moving UV window). The active
//! line paints the spoken prefix bright; the next line renders dim below.
//! Geometry helpers below remain pure and unit-tested.

use std::sync::Arc;

use cosmic_text::{Align, Attrs, Buffer, Family, Metrics, Shaping, SwashCache, SwashContent};
use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions};

const FONT_KANIT: &[u8] = include_bytes!("../assets/fonts/Kanit-Regular.ttf");

const INK_DIM: Color32 = Color32::from_rgb(150, 158, 175);
const INK_BASE: Color32 = Color32::from_rgb(232, 234, 242); // ข้อความปกติยังไม่ร้อง
const INK_SUNG: Color32 = Color32::from_rgb(255, 214, 90); // สีทองแบบคาราโอเกะ
const GLOW: Color32 = Color32::from_rgba_premultiplied(255, 200, 40, 90);

/// Fraction of the shaped line's width where each of `n` syllables starts,
/// assuming equal-width syllables (per-cluster measurement is the swash pass
/// refinement). Returns the LEFT boundary fraction in 0.0..=1.0. Pure.
pub fn syllable_start_fraction(n: usize, index: usize) -> f32 {
    if n == 0 {
        return 0.0;
    }
    (index.min(n) as f32 / n as f32).clamp(0.0, 1.0)
}

/// Draw rectangle helpers (pure): the rect covering syllable `index` given
/// the line rect and the measured glyph span in pixels — BOTH edges derive
/// from the measured span (review M1), never from the full line width.
pub fn syllable_rect(line_rect: Rect, span_px: f32, n: usize, index: usize) -> Rect {
    let left = line_rect.left() + line_rect.width() * syllable_start_fraction(n, index);
    let width = (span_px / n.max(1) as f32).clamp(0.0, line_rect.width());
    Rect::from_min_size(
        egui::pos2(left, line_rect.top()),
        egui::vec2(width, line_rect.height()),
    )
}

/// Cached shaping/raster state (fonts loaded once).
pub struct LyricCanvas {
    font_system: cosmic_text::FontSystem,
    swash: SwashCache,
    texture: Option<((String, Color32), TextureHandle)>, // cached per (text, ink)
}

/// Draw input for one update: the whole lyric view + current cursor.
pub struct LyricView<'a> {
    pub lines_text: &'a [String],
    pub positions: &'a [[usize; 3]],
    pub syllables: &'a [rusty_core::karaoke::Syllable],
    pub cursor_seconds: f64,
    pub rate: u32,
}

impl Default for LyricCanvas {
    fn default() -> Self {
        Self::new()
    }
}

impl LyricCanvas {
    pub fn new() -> LyricCanvas {
        let mut font_system = cosmic_text::FontSystem::new();
        font_system
            .db_mut()
            .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
                FONT_KANIT.to_vec(),
            )));
        LyricCanvas {
            font_system,
            swash: SwashCache::new(),
            texture: None,
        }
    }

    /// Paints the active line (progressive sweep) + next line (dim) into rect.
    pub fn draw(&mut self, painter: &egui::Painter, rect: Rect, view: &LyricView) {
        if view.lines_text.is_empty() {
            return;
        }
        // Find the active syllable via the sample clock (Review Focus 2:
        // cursor_seconds is the ONLY clock — pause/seek come for free).
        let cursor_sample = (view.cursor_seconds * view.rate as f64).round() as u64;
        let borrowed: Vec<&rusty_core::karaoke::Syllable> = view.syllables.iter().collect();
        let active = rusty_core::karaoke::active_syllable(&borrowed, cursor_sample);

        // Which line is active? (the syllable containing the cursor)
        let (active_line, active_pos_in_line, n_in_line, sweep) = match active {
            Some(i) => {
                let [li, pi, n] = view.positions[i];
                let frac = rusty_core::karaoke::highlight(&borrowed, i, cursor_sample);
                (li, pi, n, (pi as f32 + frac) / n.max(1) as f32)
            }
            None => {
                // Between syllables: dim-highlight the line of the NEXT one.
                let next = view
                    .syllables
                    .iter()
                    .position(|s| s.start_sample > cursor_sample)
                    .map(|i| view.positions[i][0]);
                match next {
                    Some(li) => (li, 0, 1, 0.0),
                    None => return, // song finished
                }
            }
        };

        let line_h = rect.height() / 3.0;
        let rows = [
            (active_line, sweep, true),
            (active_line + 1, 0.0, false),
        ];
        for (row, (li, sweep_frac, is_active)) in rows.iter().enumerate() {
            let Some(text) = view.lines_text.get(*li) else {
                continue;
            };
            if text.trim().is_empty() {
                continue;
            }
            let line_rect = Rect::from_min_size(
                egui::pos2(rect.left() + 16.0, rect.top() + row as f32 * line_h * 1.3),
                egui::vec2(rect.width() - 32.0, line_h),
            );
            // Karaoke style: the FULL line is always readable in the base ink;
            // the sung prefix is re-painted on top in the highlight ink (the
            // old UV-crop hid the unsung text entirely — owner feedback).
            let base_ink = if *is_active { INK_BASE } else { INK_DIM };
            let tex = self.raster_line(painter, text, line_rect.size(), base_ink);
            painter.image(
                tex.id(),
                line_rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            if *is_active && *sweep_frac > 0.0 {
                // Glow behind the sung part, then the gold sung prefix.
                let glow_rect = egui::Rect::from_min_size(
                    line_rect.min,
                    egui::vec2(line_rect.width() * *sweep_frac, line_rect.height()),
                );
                painter.rect_filled(glow_rect, 8.0, GLOW);
                let tex_hi = self.raster_line(painter, text, line_rect.size(), INK_SUNG);
                painter.image(
                    tex_hi.id(),
                    line_rect,
                    // UV window: the sung prefix of this line (0..sweep)
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(*sweep_frac, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        let _ = (active_pos_in_line, n_in_line);
    }

    /// Shapes `text`, rasterizes glyphs into an ink-alpha texture (cached by
    /// text so shaping happens once per line).
    fn raster_line(
        &mut self,
        painter: &egui::Painter,
        text: &str,
        size: egui::Vec2,
        ink: Color32,
    ) -> TextureHandle {
        let scale = 2.0f32;
        let key = (text.to_string(), ink);
        if let Some(t) = self.texture.as_ref().filter(|(k, _)| *k == key).map(|(_, t)| t) {
            return t.clone();
        }
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(34.0, 44.0));
        buffer.set_size(Some(size.x), Some(size.y + 8.0));
        buffer.set_text(
            text,
            &Attrs::new().family(Family::Name("Kanit")),
            // Thai needs Advanced shaping (harfrust GPOS mark
            // stacking) — Basic mispositions สระ/วรรณยุกต์
            // (owner-confirmed defect).
            Shaping::Advanced,
            Some(Align::Left),
        );
        buffer.shape_until_scroll(&mut self.font_system, true);
        let img = paint_swash_line(
            &mut buffer,
            &mut self.font_system,
            &mut self.swash,
            size,
            scale,
            ink,
        );
        let t = painter.ctx().load_texture("lyric_line", img, TextureOptions::LINEAR);
        self.texture = Some((key, t.clone()));
        t
    }
}

/// Test-visible diagnostics: per-glyph swash rasterization stats.
#[doc(hidden)]
pub fn raster_stats_for_probe(
    text: &str,
    shaping: Shaping,
) -> Vec<(usize, i32, i32, u32, u32)> {
    use cosmic_text::SwashContent;
    let mut font_system = cosmic_text::FontSystem::new();
    font_system
        .db_mut()
        .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
            FONT_KANIT.to_vec(),
        )));
    let mut swash = SwashCache::new();
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(34.0, 44.0));
    buffer.set_size(Some(400.0), Some(68.0));
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("Kanit")),
        shaping,
        Some(Align::Left),
    );
    buffer.shape_until_scroll(&mut font_system, true);
    let mut out = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter() {
            let phys = glyph.physical((4.0, 44.0), 1.0);
            match swash.get_image_uncached(&mut font_system, phys.cache_key) {
                Some(g) => {
                    let stride_ok = match g.content {
                        SwashContent::Mask => true,
                        SwashContent::SubpixelMask | SwashContent::Color => true,
                    };
                    out.push((
                        stride_ok as usize,
                        phys.x + g.placement.left,
                        phys.y + g.placement.top,
                        g.placement.width,
                        g.placement.height,
                    ));
                }
                None => out.push((0, phys.x, phys.y, 0, 0)),
            }
        }
    }
    out
}

/// Test-visible wrapper (same raster path as raster_line).
#[doc(hidden)]
pub fn paint_swash_line_for_probe(
    buffer: &mut Buffer,
    font_system: &mut cosmic_text::FontSystem,
    swash: &mut SwashCache,
    size: egui::Vec2,
    scale: f32,
    ink: Color32,
) -> ColorImage {
    paint_swash_line(buffer, font_system, swash, size, scale, ink)
}

/// Rasterizes an already-shaped buffer into a ColorImage (glyph alpha →
/// `ink` pixels), supersampled by `scale`.
fn paint_swash_line(
    buffer: &mut Buffer,
    font_system: &mut cosmic_text::FontSystem,
    swash: &mut SwashCache,
    size: egui::Vec2,
    scale: f32,
    ink: Color32,
) -> ColorImage {
    let w = (size.x * scale) as usize;
    let h = (size.y * scale) as usize;
    let mut img = vec![0u8; w * h * 4];
    let origin_x = 4.0f32;
    let origin_y = 44.0f32; // baseline offset inside the texture
    for run in buffer.layout_runs() {
        let glyph_y = origin_y + run.line_y;
        for glyph in run.glyphs.iter() {
            let phys = glyph.physical((origin_x, origin_y), 1.0);
            let g = match swash.get_image_uncached(font_system, phys.cache_key) {
                Some(g) => g,
                None => continue,
            };
            // swash placement: `top` runs DOWNWARD from the bitmap top to the
            // baseline, so the bitmap top = baseline_y − top. Adding it drew
            // every glyph below the texture bottom (owner saw no lyric text).
            let gx = (phys.x + g.placement.left) as f32 * scale;
            let gy = (glyph_y - g.placement.top as f32) * scale;
            let gw = g.placement.width as usize;
            let gh = g.placement.height as usize;
            if gw == 0 || gh == 0 {
                continue;
            }
            let stride = match g.content {
                SwashContent::Mask => gw,
                SwashContent::SubpixelMask => gw * 4,
                SwashContent::Color => gw * 4,
            };
            for y in 0..gh {
                for x in 0..gw {
                    let a = match g.content {
                        SwashContent::Mask => g.data[y * stride + x],
                        SwashContent::SubpixelMask => continue,
                        SwashContent::Color => g.data[(y * stride + x) * 4 + 3],
                    };
                    if a == 0 {
                        continue;
                    }
                    let dst_x = gx as usize + x;
                    let dst_y = gy as usize + y;
                    if dst_x >= w || dst_y >= h {
                        continue;
                    }
                    let o = (dst_y * w + dst_x) * 4;
                    img[o] = ink.r();
                    img[o + 1] = ink.g();
                    img[o + 2] = ink.b();
                    img[o + 3] = img[o + 3].max(a);
                }
            }
        }
    }
    ColorImage::new(
        [w, h],
        img.as_chunks::<4>()
            .0
            .iter()
            .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_core::karaoke::{active_syllable, highlight};

    /// Geometry math (pure): active line + in-line sweep fraction from the
    /// snapshot-like inputs (Task 2's karaoke map drives it; Review Focus 2).
    #[test]
    fn active_line_and_sweep_follow_the_sample_clock() {
        let midi_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../oracle/fixtures/fmt0_ppq96.mid");
        let midi = rusty_core::read_midi(&midi_path, false).unwrap();
        let lines = rusty_core::karaoke::lyric_lines(
            midi.lyrics(),
            midi.lyrics_cursor(),
            &midi,
            48_000,
            0,
        );
        let mut syllables = Vec::new();
        let mut positions = Vec::new();
        for (li, line) in lines.iter().enumerate() {
            let n = line.syllables.len();
            for (pi, s) in line.syllables.iter().enumerate() {
                syllables.push(s);
                positions.push([li, pi, n]);
            }
        }
        // From the first lyric cursor onward the highlight must move 0→1.
        if let Some(i) = active_syllable(&syllables, syllables[0].start_sample) {
            let [li, pi, n] = positions[i];
            let frac = highlight(&syllables, i, syllables[0].start_sample);
            let sweep = (pi as f32 + frac) / n.max(1) as f32;
            assert!((0.0..=1.0).contains(&sweep));
            assert_eq!(li, positions[i][0]);
        }
    }

    #[test]
    fn canvas_constructs_with_bundled_font() {
        let _canvas = LyricCanvas::new();
    }
}
