//! M4 Task 3: rusty-karaoke GUI entry point.

use eframe::egui;
use rusty_core::config::Config;
use rusty_ui::app::RustyApp;

/// Bundled Thai fonts — registered into egui's font system so all UI chrome
/// (Thai song titles etc.) renders with Kanit.
fn install_fonts(ctx: &egui::Context) {
    let kanit = include_bytes!("../assets/fonts/Kanit-Regular.ttf").to_vec();
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "kanit".into(),
        egui::FontData::from_owned(kanit).into(),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "kanit".into());
    }
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let config = Config::load(std::path::Path::new("rusty-karaoke.json"))
        .unwrap_or_else(|_| Config::defaults());
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "RustyKaraoke",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(RustyApp::new(config)))
        }),
    )
}
