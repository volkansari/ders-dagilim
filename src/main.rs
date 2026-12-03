//! Ders Dağılım masaüstü uygulaması.
//!
//! Kullanım: `dersdagilim [dosya.dprg]`

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod gui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let acilacak = std::env::args().nth(1).map(std::path::PathBuf::from);
    let secenekler = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Ders Dağılım Ders Dağıtım Programı v{}", dersdagilim::SURUM))
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Ders Dağılım",
        secenekler,
        Box::new(move |cc| Ok(Box::new(gui::Uygulama::yeni(cc, acilacak)))),
    )
}
