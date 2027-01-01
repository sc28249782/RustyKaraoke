//! M4 Task 4: LyricCanvas — shaped lyric line painter with progressive
//! syllable highlight. Geometry (pure) is unit-tested; drawing reuses the
//! Task 1 spike rasterization (layout_runs → swash → ColorImage → Painter).

use egui::Rect;

/// Fraction of the shaped line's width where each of `n` syllables starts,
/// assuming equal-width syllables (the shaped line distributes chars left to
/// right; per-cluster measurement is Task 1's swash pass refinement).
/// Returns the LEFT boundary fraction of syllable `index` in 0.0..=1.0.
/// Pure — unit-tested headless.
pub fn syllable_start_fraction(n: usize, index: usize) -> f32 {
    if n == 0 {
        return 0.0;
    }
    (index.min(n) as f32 / n as f32).clamp(0.0, 1.0)
}

/// Draw rectangle helpers (pure): the rect in which syllable `index` lives
/// given the line rect and the total glyph span already measured in pixels.
/// The painter maps these to glyph-cluster boundaries via swash widths.
pub fn syllable_rect(line_rect: Rect, span_px: f32, n: usize, index: usize) -> Rect {
    let left = line_rect.left() + line_rect.width() * syllable_start_fraction(n, index);
    let width = (span_px / line_rect.width().max(1.0) / n.max(1) as f32)
        .clamp(0.0, 1.0)
        * line_rect.width();
    Rect::from_min_size(
        egui::pos2(left, line_rect.top()),
        egui::vec2(width, line_rect.height()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions_partition_the_line() {
        assert_eq!(syllable_start_fraction(3, 0), 0.0);
        assert!((syllable_start_fraction(3, 1) - 1.0 / 3.0).abs() < 0.001);
        assert!((syllable_start_fraction(3, 3) - 1.0).abs() < 0.001);
        assert_eq!(syllable_start_fraction(0, 0), 0.0);
    }

    #[test]
    fn syllable_rect_clamps_and_partitions() {
        let line = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 40.0));
        let r0 = syllable_rect(line, 300.0, 3, 0);
        let r2 = syllable_rect(line, 300.0, 3, 2);
        assert_eq!(r0.left(), 0.0);
        assert!((r2.left() - 200.0).abs() < 0.001);
        assert_eq!(r0.top(), line.top());
    }
}
