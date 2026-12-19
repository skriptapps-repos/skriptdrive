// Pas de console en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core; // toujours référencé via `crate::core::…` pour éviter toute ambiguïté avec la crate `core`
mod editor;
mod ui;

use std::path::PathBuf;

use eframe::egui;

/// Icône de fenêtre générée par build.rs depuis assets/logo.svg.
fn load_icon() -> Option<egui::IconData> {
    let bytes: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon256.png"));
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    Some(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

fn main() -> eframe::Result<()> {
    // « Ouvrir avec Skript Drive » : le chemin arrive en premier argument.
    let start = std::env::args_os().nth(1).map(PathBuf::from);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Skript Drive")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 420.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Skript Drive",
        options,
        Box::new(move |cc| Ok(Box::new(app::SkriptDrive::new(cc, start)))),
    )
}
