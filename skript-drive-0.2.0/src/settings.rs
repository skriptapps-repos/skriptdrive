//! Paramètres persistants : JSON dans `%APPDATA%\Skript Apps\Skript Drive\settings.json`.
//! Tous les champs ont une valeur par défaut (`#[serde(default)]`) : un fichier ancien ou
//! incomplet reste lisible après une mise à jour.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Enum « à choix » : libellé + liste complète, pour fabriquer des sélecteurs génériques.
pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
}

/// Déclare un enum « à choix » avec libellé et liste complète (pour les sélecteurs).
macro_rules! choice {
    ($name:ident { $($var:ident => $label:expr),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $($var),+ }
        #[allow(dead_code)]
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn label(self) -> &'static str {
                match self { $($name::$var => $label),+ }
            }
        }
        impl Choice for $name {
            const ALL: &'static [Self] = &[$($name::$var),+];
            fn label(self) -> &'static str {
                match self { $($name::$var => $label),+ }
            }
        }
    };
}

choice!(Mode { Light => "Clair", Dark => "Sombre", Amoled => "AMOLED" });
choice!(Glass { Off => "Aucun", Soft => "Léger", Normal => "Normal", Max => "Intense" });
choice!(Radius { Sharp => "Anguleux", Normal => "Normal", Round => "Arrondi" });
choice!(Density { Compact => "Compacte", Normal => "Normale", Airy => "Aérée" });
choice!(AnimSpeed { Slow => "Lente", Normal => "Normale", Fast => "Rapide" });
choice!(Background { Flat => "Uni", Aurora => "Aurore", Mesh => "Maillage", Dots => "Points", Grid => "Grille" });
choice!(PerfMode { Quality => "Qualité", Balanced => "Équilibré", Performance => "Performance" });
choice!(UiFont { System => "Système (Segoe UI)", Default => "Intégrée", Mono => "Monospace" });
choice!(DateFmt { Fr => "jj/mm/aaaa hh:mm", Iso => "aaaa-mm-jj hh:mm", Short => "jj/mm/aa" });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // ── Apparence ──
    pub preset: String,
    pub mode: Mode,
    pub accent: [u8; 3],
    pub accent2: [u8; 3],
    pub glass: Glass,
    pub radius: Radius,
    pub density: Density,
    pub background: Background,
    pub bg_animated: bool,
    pub ui_font: UiFont,
    pub font_size: f32,
    pub ui_scale: f32,
    pub high_contrast: bool,
    pub shadows: bool,
    pub show_icons: bool,

    // ── Animations ──
    pub animations: bool,
    pub anim_speed: AnimSpeed,
    pub hover_gradient: bool,
    pub gradient_intensity: f32,
    pub gradient_speed: f32,
    pub smooth_list: bool,

    // ── Performance ──
    pub perf_mode: PerfMode,
    pub vsync: bool,
    pub msaa: bool,
    pub threads: u32,
    pub drive_refresh_s: u32,

    // ── Fichiers ──
    pub show_hidden: bool,
    pub show_sidebar: bool,
    pub col_modified: bool,
    pub col_kind: bool,
    pub col_size: bool,
    pub date_format: DateFmt,
    pub confirm_delete: bool,

    // ── Éditeur rapide ──
    pub editor_numbers: bool,
    pub max_edit_mb: u32,
    pub image_max_mb: u32,
    pub max_image_dim: u32,
    pub hex_kb: u32,
    pub debounce_ms: u32,

    // ── Divers ──
    pub last_seen_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preset: "ocean".into(),
            mode: Mode::Dark,
            accent: [2, 132, 199],   // #0284c7 — bleu du logo
            accent2: [56, 189, 248], // #38bdf8 — cyan du logo
            glass: Glass::Normal,
            radius: Radius::Normal,
            density: Density::Normal,
            background: Background::Aurora,
            bg_animated: false,
            ui_font: UiFont::System,
            font_size: 13.0,
            ui_scale: 1.0,
            high_contrast: false,
            shadows: true,
            show_icons: true,

            animations: true,
            anim_speed: AnimSpeed::Normal,
            hover_gradient: true,
            gradient_intensity: 0.7,
            gradient_speed: 1.0,
            smooth_list: true,

            perf_mode: PerfMode::Balanced,
            vsync: true,
            msaa: false,
            threads: 0,
            drive_refresh_s: 15,

            show_hidden: false,
            show_sidebar: true,
            col_modified: true,
            col_kind: true,
            col_size: true,
            date_format: DateFmt::Fr,
            confirm_delete: true,

            editor_numbers: true,
            max_edit_mb: 2,
            image_max_mb: 64,
            max_image_dim: 2048,
            hex_kb: 64,
            debounce_ms: 70,

            last_seen_version: String::new(),
        }
    }
}

impl Settings {
    /// Hauteur d'une ligne de la liste de fichiers.
    pub fn row_h(&self) -> f32 {
        match self.density {
            Density::Compact => 20.0,
            Density::Normal => 24.0,
            Density::Airy => 30.0,
        }
    }

    pub fn radius_px(&self) -> f32 {
        match self.radius {
            Radius::Sharp => 3.0,
            Radius::Normal => 8.0,
            Radius::Round => 13.0,
        }
    }

    /// Ramène chaque valeur dans une plage raisonnable (fichier édité à la main).
    pub fn sanitize(&mut self) {
        self.font_size = self.font_size.clamp(10.0, 20.0);
        self.ui_scale = self.ui_scale.clamp(0.75, 2.0);
        self.gradient_intensity = self.gradient_intensity.clamp(0.1, 1.0);
        self.gradient_speed = self.gradient_speed.clamp(0.2, 3.0);
        self.threads = self.threads.min(128);
        self.drive_refresh_s = self.drive_refresh_s.clamp(3, 600);
        self.max_edit_mb = self.max_edit_mb.clamp(1, 256);
        self.image_max_mb = self.image_max_mb.clamp(1, 1024);
        self.max_image_dim = self.max_image_dim.clamp(256, 16384);
        self.hex_kb = self.hex_kb.clamp(1, 4096);
        self.debounce_ms = self.debounce_ms.min(1000);
    }

    /// Réglages qui ne s'appliquent qu'au prochain lancement.
    pub fn needs_restart(&self, launch: &Settings) -> bool {
        self.vsync != launch.vsync || self.msaa != launch.msaa || self.threads != launch.threads
    }
}

pub fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Skript Apps").join("Skript Drive"))
}

fn config_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.json"))
}

pub fn load() -> Settings {
    let mut s = config_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
        .unwrap_or_default();
    s.sanitize();
    s
}

/// Écriture atomique (fichier temporaire + renommage) : jamais de JSON à moitié écrit.
pub fn save(s: &Settings) {
    let Some(file) = config_file() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(json) = serde_json::to_string_pretty(s) else { return };
    let tmp = file.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &file).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}
