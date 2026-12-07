#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod cleaner;
mod presets;
mod settings;
mod ui;
mod win32;

use eframe::{NativeOptions, egui};
use std::env;
use ui::CacheCleanerApp;

fn main() -> eframe::Result<()> {
    let args = env::args().collect::<Vec<_>>();
    let native_options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Cache Cleaner")
            .with_inner_size([800.0, 640.0])
            .with_min_inner_size([720.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Cache Cleaner",
        native_options,
        Box::new(move |_cc| Ok(Box::new(CacheCleanerApp::new(args)))),
    )
}
