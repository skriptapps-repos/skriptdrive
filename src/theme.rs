//! Thème de l'application.
//!
//! Le langage visuel (panneaux vitrés arrondis, dégradé accent → accent 2, presets, niveaux de
//! verre / densité / animations) vient de Skript Draft ; seules les couleurs changent : la palette
//! par défaut est tirée du logo (marine #1e3a8a → bleu #0284c7 → cyan #38bdf8, fond ardoise #0f172a).

use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

use eframe::egui::epaint::Shadow;
use eframe::egui::{
    self, vec2, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
};

use crate::settings::{AnimSpeed, Background, Glass, Mode, PerfMode, Settings, UiFont};

// ───────────────────────── Couleurs ─────────────────────────

pub const fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// Mélange deux couleurs OPAQUES.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Couleur opaque `c` avec une opacité `a` (0..1).
pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub side: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub hover: Color32,
    pub soft: Color32,
    pub input: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub danger: Color32,
    pub ok: Color32,
    pub warn: Color32,
}

pub fn palette_for(mode: Mode, accent: [u8; 3], accent2: [u8; 3], high_contrast: bool) -> Palette {
    let accent = Color32::from_rgb(accent[0], accent[1], accent[2]);
    let accent2 = Color32::from_rgb(accent2[0], accent2[1], accent2[2]);
    let mut p = match mode {
        Mode::Light => Palette {
            bg: rgb(0xe9f1fb),
            panel: rgb(0xffffff),
            side: rgb(0xf4f8fd),
            line: rgb(0xd9e4f1),
            line_strong: rgb(0xc3d2e6),
            text: rgb(0x0f172a),
            text2: rgb(0x334155),
            muted: rgb(0x64748b),
            faint: rgb(0x9aa7bb),
            hover: mix(rgb(0xeef3fa), accent, 0.10),
            soft: rgb(0xf1f6fc),
            input: rgb(0xf8fbff),
            accent,
            accent2,
            danger: rgb(0xd93a3a),
            ok: rgb(0x16a34a),
            warn: rgb(0xd97706),
        },
        Mode::Dark => Palette {
            bg: rgb(0x0a1020),
            panel: rgb(0x111a2f),
            side: rgb(0x0d1527),
            line: rgb(0x1e2b47),
            line_strong: rgb(0x2c3d61),
            text: rgb(0xe6edf8),
            text2: rgb(0xc3cee2),
            muted: rgb(0x8d9bb6),
            faint: rgb(0x5d6b88),
            hover: mix(rgb(0x18243f), accent, 0.12),
            soft: rgb(0x142038),
            input: rgb(0x0b1324),
            accent,
            accent2,
            danger: rgb(0xf06666),
            ok: rgb(0x4ade80),
            warn: rgb(0xfacc15),
        },
        Mode::Amoled => Palette {
            bg: rgb(0x000000),
            panel: rgb(0x070b14),
            side: rgb(0x03060c),
            line: rgb(0x131b2c),
            line_strong: rgb(0x1f2a42),
            text: rgb(0xf0f4fb),
            text2: rgb(0xcdd4e4),
            muted: rgb(0x8f9ab2),
            faint: rgb(0x566079),
            hover: mix(rgb(0x0f1626), accent, 0.12),
            soft: rgb(0x0b111e),
            input: rgb(0x04070d),
            accent,
            accent2,
            danger: rgb(0xf06666),
            ok: rgb(0x4ade80),
            warn: rgb(0xfacc15),
        },
    };
    if high_contrast {
        p.line = p.line_strong;
        p.muted = p.text2;
        p.faint = p.muted;
    }
    p
}

pub fn palette(s: &Settings) -> Palette {
    palette_for(s.mode, s.accent, s.accent2, s.high_contrast)
}

// ───────────────────────── Presets ─────────────────────────

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub mode: Mode,
    pub accent: [u8; 3],
    pub accent2: [u8; 3],
    pub background: Background,
    pub glass: Glass,
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "ocean", name: "Océan (logo)", mode: Mode::Dark, accent: [2, 132, 199], accent2: [56, 189, 248], background: Background::Aurora, glass: Glass::Normal },
    Preset { id: "classic", name: "Clair classique", mode: Mode::Light, accent: [2, 132, 199], accent2: [56, 189, 248], background: Background::Aurora, glass: Glass::Normal },
    Preset { id: "abyss", name: "Abysses AMOLED", mode: Mode::Amoled, accent: [34, 211, 238], accent2: [59, 130, 246], background: Background::Flat, glass: Glass::Off },
    Preset { id: "nord", name: "Nord", mode: Mode::Dark, accent: [136, 192, 208], accent2: [94, 129, 172], background: Background::Mesh, glass: Glass::Soft },
    Preset { id: "sepia", name: "Sépia", mode: Mode::Light, accent: [160, 82, 45], accent2: [194, 65, 12], background: Background::Flat, glass: Glass::Off },
    Preset { id: "forest", name: "Forêt", mode: Mode::Dark, accent: [74, 222, 128], accent2: [22, 163, 74], background: Background::Grid, glass: Glass::Soft },
    Preset { id: "midnight", name: "Minuit", mode: Mode::Dark, accent: [244, 114, 182], accent2: [167, 139, 250], background: Background::Dots, glass: Glass::Max },
];

impl Preset {
    pub fn apply(&self, s: &mut Settings) {
        s.preset = self.id.to_string();
        s.mode = self.mode;
        s.accent = self.accent;
        s.accent2 = self.accent2;
        s.background = self.background;
        s.glass = self.glass;
    }
}

/// (nom, accent, accent 2)
pub const ACCENTS: &[(&str, [u8; 3], [u8; 3])] = &[
    ("Bleu logo", [2, 132, 199], [56, 189, 248]),
    ("Marine", [30, 58, 138], [2, 132, 199]),
    ("Turquoise", [13, 148, 136], [56, 189, 248]),
    ("Violet", [124, 58, 237], [236, 72, 153]),
    ("Vert", [22, 163, 74], [163, 230, 53]),
    ("Orange", [234, 88, 12], [245, 158, 11]),
    ("Rose", [219, 39, 119], [249, 115, 22]),
    ("Rouge", [220, 38, 38], [244, 63, 94]),
    ("Ardoise", [71, 85, 105], [124, 58, 237]),
];

// ───────────────────────── État global des effets ─────────────────────────
// Lu par les widgets (boutons, onglets, lignes…) sans devoir faire circuler `Settings` partout.

#[derive(Clone, Copy)]
pub struct Fx {
    pub anim: bool,
    pub dur_k: f32,
    pub hover_gradient: bool,
    pub intensity: f32,
    pub flow: f32,
    pub low: bool,
    pub quality: bool,
    pub smooth_list: bool,
    pub dark: bool,
    pub pal: Palette,
    pub r: f32,
    pub panel_r: f32,
    pub glass_a: f32,
    pub shadows: bool,
}

fn build_fx(s: &Settings) -> Fx {
    let low = s.perf_mode == PerfMode::Performance;
    Fx {
        anim: s.animations,
        dur_k: match s.anim_speed {
            AnimSpeed::Slow => 1.7,
            AnimSpeed::Normal => 1.0,
            AnimSpeed::Fast => 0.55,
        },
        hover_gradient: s.hover_gradient,
        intensity: s.gradient_intensity,
        flow: s.gradient_speed,
        low,
        quality: s.perf_mode == PerfMode::Quality,
        smooth_list: s.smooth_list,
        dark: s.mode != Mode::Light,
        pal: palette(s),
        r: s.radius_px(),
        panel_r: s.radius_px() + 6.0,
        glass_a: match s.glass {
            Glass::Off => 1.0,
            Glass::Soft => 0.93,
            Glass::Normal => 0.82,
            Glass::Max => 0.62,
        },
        shadows: s.shadows && !low,
    }
}

static FX: OnceLock<RwLock<Fx>> = OnceLock::new();

fn cell() -> &'static RwLock<Fx> {
    FX.get_or_init(|| RwLock::new(build_fx(&Settings::default())))
}

pub fn fx() -> Fx {
    *cell().read().unwrap_or_else(|e| e.into_inner())
}

fn set_fx(f: Fx) {
    *cell().write().unwrap_or_else(|e| e.into_inner()) = f;
}

// ───────────────────────── Application au contexte egui ─────────────────────────

pub fn apply(ctx: &egui::Context, s: &Settings) {
    let f = build_fx(s);
    let p = f.pal;
    set_fx(f);

    let r = f.r;
    let mut v = if f.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = None;
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = alpha(p.panel, 0.98);
    v.window_stroke = Stroke::new(1.0_f32, p.line_strong);
    v.window_rounding = Rounding::same(f.panel_r + 2.0);
    v.menu_rounding = Rounding::same(r + 2.0);
    let shadow = |dy: f32, blur: f32, a: u8| Shadow {
        offset: vec2(0.0, if f.shadows { dy } else { 0.0 }),
        blur: if f.shadows { blur } else { 0.0 },
        spread: 0.0,
        color: if f.shadows { Color32::from_black_alpha(a) } else { Color32::TRANSPARENT },
    };
    v.window_shadow = shadow(12.0, 38.0, if f.dark { 140 } else { 60 });
    v.popup_shadow = shadow(8.0, 26.0, if f.dark { 130 } else { 55 });
    v.faint_bg_color = alpha(p.soft, 0.55);
    v.extreme_bg_color = p.input;
    v.code_bg_color = p.soft;
    v.hyperlink_color = p.accent2;
    v.selection.bg_fill = alpha(p.accent, if f.dark { 0.40 } else { 0.26 });
    v.selection.stroke = Stroke::new(1.0_f32, p.accent2);

    let rounding = Rounding::same(r);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text2);
    w.noninteractive.rounding = rounding;

    w.inactive.bg_fill = p.soft;
    w.inactive.weak_bg_fill = alpha(p.soft, 0.7);
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.inactive.rounding = rounding;

    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, alpha(p.accent2, 0.65));
    w.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.hovered.rounding = rounding;

    w.active.bg_fill = alpha(p.accent, 0.35);
    w.active.weak_bg_fill = alpha(p.accent, 0.35);
    w.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    w.active.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.active.rounding = rounding;

    w.open.bg_fill = p.hover;
    w.open.weak_bg_fill = p.hover;
    w.open.bg_stroke = Stroke::new(1.0_f32, p.line_strong);
    w.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.open.rounding = rounding;

    let fs = s.font_size;
    let (item, pad, min_h) = match s.density {
        crate::settings::Density::Compact => (vec2(6.0, 3.0), vec2(6.0, 2.0), 20.0),
        crate::settings::Density::Normal => (vec2(8.0, 5.0), vec2(8.0, 4.0), 24.0),
        crate::settings::Density::Airy => (vec2(10.0, 7.0), vec2(10.0, 6.0), 30.0),
    };
    let anim_time = if f.anim { 0.14 * f.dur_k } else { 0.0 };

    ctx.style_mut(|st| {
        st.visuals = v;
        st.spacing.item_spacing = item;
        st.spacing.button_padding = pad;
        st.spacing.interact_size.y = min_h;
        st.animation_time = anim_time;
        st.text_styles = BTreeMap::from([
            (TextStyle::Small, FontId::new((fs - 2.0).max(8.0), FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(fs, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(fs, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(fs + 5.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(fs, FontFamily::Monospace)),
        ]);
    });
    ctx.set_zoom_factor(s.ui_scale);
}

// ───────────────────────── Polices ─────────────────────────

fn windows_font(file: &str) -> Option<Vec<u8>> {
    let root = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot"))?;
    std::fs::read(std::path::PathBuf::from(root).join("Fonts").join(file)).ok()
}

/// Police de l'interface : Segoe UI (Windows) à la place de la police intégrée, avec
/// Segoe UI Symbol en secours pour les flèches et pictogrammes.
pub fn apply_fonts(ctx: &egui::Context, choice: UiFont) {
    let mut fonts = FontDefinitions::default();
    let mut fallback: Vec<String> = Vec::new();

    if let Some(bytes) = windows_font("seguisym.ttf") {
        fonts.font_data.insert("seguisym".to_owned(), FontData::from_owned(bytes).into());
        fallback.push("seguisym".to_owned());
    }
    let primary: Option<(&str, Vec<u8>)> = match choice {
        UiFont::Default => None,
        UiFont::System => windows_font("segoeui.ttf").map(|b| ("segoeui", b)),
        UiFont::Mono => windows_font("CascadiaMono.ttf")
            .map(|b| ("cascadia", b))
            .or_else(|| windows_font("consola.ttf").map(|b| ("consolas", b))),
    };
    if let Some((name, bytes)) = primary {
        fonts.font_data.insert(name.to_owned(), FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, name.to_owned());
    }
    for name in fallback {
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
}
