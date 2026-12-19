// Pas de console en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod changelog;
mod core; // toujours référencé via `crate::core::…` pour éviter toute ambiguïté avec la crate `core`
mod editor;
mod settings;
mod theme;
mod ui;

use std::path::PathBuf;

use eframe::egui;

/// Icône de l'application (PNG 256 px) générée par build.rs depuis assets/logo.svg.
/// Sert d'icône de fenêtre et de logo dans la barre d'outils.
pub const LOGO_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon256.png"));

fn load_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(LOGO_PNG).ok()?.into_rgba8();
    Some(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

fn main() -> eframe::Result<()> {
    // « Ouvrir avec Skript Drive » : le chemin arrive en premier argument.
    let start = std::env::args_os().nth(1).map(PathBuf::from);

    // Paramètres lus avant la création de la fenêtre : certains (threads, vsync, MSAA)
    // ne peuvent s'appliquer qu'au démarrage.
    let st = settings::load();
    if st.threads > 0 {
        let _ = rayon::ThreadPoolBuilder::new().num_threads(st.threads as usize).build_global();
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Skript Drive")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 420.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: st.vsync,
        multisampling: if st.msaa { 4 } else { 0 },
        ..Default::default()
    };
    eframe::run_native(
        "Skript Drive",
        options,
        Box::new(move |cc| Ok(Box::new(app::SkriptDrive::new(cc, start, st)))),
    )
}
