//! M4 Task 1 spike: open an eframe window on WSLg, shape a Thai string with
//! cosmic-text (bundled Kanit/Sarabun), rasterize glyphs via swash, and blit
//! them through egui's Painter — static line + a moving highlight window.

use std::sync::Arc;

use cosmic_text::{Align, Attrs, Buffer, Family, Metrics, Shaping, SwashCache, SwashContent};
use eframe::egui;

const THAI_LINE: &str = "ครัวเรือน สวัสดี ๐้็๊ ทดสอบ Thai shaping ABC 123";
const FONT_KANIT: &[u8] = include_bytes!("../../assets/fonts/Kanit-Regular.ttf");
const FONT_SARABUN: &[u8] = include_bytes!("../../assets/fonts/Sarabun-Regular.ttf");

struct Spike {
    swash: SwashCache,
}

impl eframe::App for Spike {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("M4 Task 1 spike — Thai shaping via cosmic-text");
            ui.label(format!("egui label comparison (may lack shaping): {THAI_LINE}"));
            let rect = ui.available_rect_before_wrap();
            let painter = ui.painter_at(rect);

            let mut font_system = cosmic_text::FontSystem::new();
            font_system
                .db_mut()
                .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
                    FONT_KANIT.to_vec(),
                )));
            font_system
                .db_mut()
                .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
                    FONT_SARABUN.to_vec(),
                )));
            let mut buffer = Buffer::new(&mut font_system, Metrics::new(48.0, 64.0));
            buffer.set_size(Some(rect.width()), Some(120.0));
            buffer.set_text(
                THAI_LINE,
                &Attrs::new().family(Family::Name("Kanit")),
                Shaping::Basic,
                Some(Align::Left),
            );
            buffer.shape_until_scroll(&mut font_system, true);

            let progress = ((ui.input(|i| i.time) % 3.0) / 3.0) as f32; // moving highlight window
            let scale = 2.0f32;
            let tex = paint_swash_line(
                &mut buffer,
                &mut font_system,
                &mut self.swash,
                egui::Vec2::new(rect.width(), 130.0),
                scale,
            );
            let texture = ui
                .ctx()
                .load_texture("thai_line", tex, egui::TextureOptions::LINEAR);
            painter.image(
                texture.id(),
                egui::Rect::from_min_size(
                    egui::Pos2::new(rect.left(), rect.top() + 60.0),
                    egui::Vec2::new(rect.width(), 130.0),
                ),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(progress, 1.0)),
                egui::Color32::WHITE,
            );
            ui.ctx().request_repaint();
        });
    }
}

/// Takes an already-shaped buffer and rasterizes it into an egui ColorImage
/// (glyph alpha → near-white pixels), supersampled by `scale`.
fn paint_swash_line(
    buffer: &mut Buffer,
    font_system: &mut cosmic_text::FontSystem,
    swash: &mut SwashCache,
    size: egui::Vec2,
    scale: f32,
) -> egui::ColorImage {
    let w = (size.x * scale) as usize;
    let h = (size.y * scale) as usize;
    let mut img = vec![0u8; w * h * 4];
    let origin_x = 6.0f32;
    let origin_y = 60.0f32; // baseline offset inside the texture
    for run in buffer.layout_runs() {
        let glyph_y = origin_y + run.line_y;
        for glyph in run.glyphs.iter() {
            let phys = glyph.physical((origin_x, origin_y), 1.0);
            let g = match swash.get_image_uncached(font_system, phys.cache_key) {
                Some(g) => g,
                None => continue,
            };
            let gx = (phys.x + g.placement.left) as f32 * scale;
            let gy = (glyph_y + g.placement.top as f32) * scale;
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
                    img[o] = 235;
                    img[o + 1] = 240;
                    img[o + 2] = 255;
                    img[o + 3] = img[o + 3].max(a);
                }
            }
        }
    }
    egui::ColorImage::new(
        [w, h],
        img.as_chunks::<4>()
            .0
            .iter()
            .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .collect(),
    )
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "RustyKaraoke spike",
        options,
        Box::new(|_cc| Ok(Box::new(Spike { swash: SwashCache::new() }))),
    )
}
