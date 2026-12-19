//! Effets visuels : dégradés en mouvement au survol, animations de glissement + fondu,
//! onglets animés, fenêtres modales, fond d'écran, cadres vitrés.
//!
//! Tout est piloté par `theme::fx()` (animations activées ou non, vitesse, mode performance).
//! Sans animations, toutes les durées valent 0 : aucun état intermédiaire n'est jamais dessiné.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use eframe::egui::epaint::Shadow;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Context, FontId, Id, Margin, Mesh, Pos2, Rect, Response, RichText, Rounding,
    Sense, Shape, Stroke, Ui, Vec2, Visuals,
};

use crate::settings::{Background, Settings};
use crate::theme::{self, alpha, mix, Fx};

// ───────────────────────── Temps et courbes ─────────────────────────

/// Durée effective (0 si les animations sont coupées).
pub fn dur(base: f32) -> f32 {
    let f = theme::fx();
    if f.anim {
        base * f.dur_k
    } else {
        0.0
    }
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Avancement 0..1 d'une animation démarrée à `start` (1 si animations coupées).
pub fn progress(start: Instant, base: f32) -> f32 {
    let d = dur(base);
    if d <= 0.0 {
        return 1.0;
    }
    (start.elapsed().as_secs_f32() / d).clamp(0.0, 1.0)
}

pub fn anim_bool(ctx: &Context, id: Id, v: bool, base: f32) -> f32 {
    let d = dur(base);
    if d <= 0.0 {
        return if v { 1.0 } else { 0.0 };
    }
    ctx.animate_bool_with_time(id, v, d)
}

/// Apparition d'un élément affiché tant qu'il est ouvert (menu egui, popup…) : recommence à 0
/// chaque fois qu'il réapparaît après une absence. Renvoie 0..1 (déjà adouci).
pub fn appear(ctx: &Context, id: Id, base: f32) -> f32 {
    let d = dur(base);
    if d <= 0.0 {
        return 1.0;
    }
    let now = ctx.input(|i| i.time);
    let (mut start, last) = ctx.data(|m| m.get_temp::<(f64, f64)>(id)).unwrap_or((now, f64::NEG_INFINITY));
    if now - last > 0.3 {
        start = now;
    }
    ctx.data_mut(|m| m.insert_temp(id, (start, now)));
    let p = (((now - start) as f32) / d).clamp(0.0, 1.0);
    if p < 1.0 {
        ctx.request_repaint();
    }
    ease_out(p)
}

/// Rend tout le contenu d'un `Ui` translucide (fondu) en jouant sur ses `Visuals`.
pub fn fade_visuals(v: &mut Visuals, a: f32) {
    if a >= 0.999 {
        return;
    }
    let a = a.clamp(0.0, 1.0);
    let text = v.text_color();
    v.override_text_color = Some(text.gamma_multiply(a));
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_fill = w.bg_fill.gamma_multiply(a);
        w.weak_bg_fill = w.weak_bg_fill.gamma_multiply(a);
        w.bg_stroke.color = w.bg_stroke.color.gamma_multiply(a);
        w.fg_stroke.color = w.fg_stroke.color.gamma_multiply(a);
    }
    v.selection.bg_fill = v.selection.bg_fill.gamma_multiply(a);
    v.selection.stroke.color = v.selection.stroke.color.gamma_multiply(a);
    v.extreme_bg_color = v.extreme_bg_color.gamma_multiply(a);
    v.faint_bg_color = v.faint_bg_color.gamma_multiply(a);
    v.code_bg_color = v.code_bg_color.gamma_multiply(a);
    v.hyperlink_color = v.hyperlink_color.gamma_multiply(a);
}

// ───────────────────────── Dégradé en mouvement ─────────────────────────

/// Forme « dégradé qui défile » (accent → accent 2) à poser derrière un widget survolé.
/// Les extrémités suivent l'arrondi du widget. `period` : largeur d'une bande en pixels.
pub fn flow_shape(rect: Rect, rounding: f32, vis: f32, strength: f32, period: f32, time: f64) -> Shape {
    let f = theme::fx();
    let k = (vis * strength * f.intensity).clamp(0.0, 1.0);
    if k <= 0.004 || rect.width() < 2.0 || rect.height() < 2.0 {
        return Shape::Noop;
    }
    let r = rounding.min(rect.height() * 0.5).min(rect.width() * 0.5).max(0.0);
    let cols: usize = if f.low {
        6
    } else if f.quality {
        28
    } else {
        16
    };
    let phase = if f.low || !f.anim { 0.0 } else { ((time as f32) * 0.55 * f.flow).rem_euclid(1.0) };

    let mut xs: Vec<f32> = (0..=cols).map(|i| rect.left() + rect.width() * i as f32 / cols as f32).collect();
    if r > 0.5 {
        for j in 1..4 {
            let d = r * j as f32 / 4.0;
            xs.push(rect.left() + d);
            xs.push(rect.right() - d);
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);

    let mut mesh = Mesh::default();
    for &x in &xs {
        let d = if x < rect.left() + r {
            rect.left() + r - x
        } else if x > rect.right() - r {
            x - (rect.right() - r)
        } else {
            0.0
        };
        let inset = if r > 0.0 && d > 0.0 { r - (r * r - d * d).max(0.0).sqrt() } else { 0.0 };
        let p = ((x - rect.left()) / period - phase).rem_euclid(1.0);
        let bump = (p * PI).sin().powi(2);
        let col = alpha(mix(f.pal.accent, f.pal.accent2, p), k * (0.10 + 0.30 * bump));
        mesh.colored_vertex(pos2(x, rect.top() + inset), col);
        mesh.colored_vertex(pos2(x, rect.bottom() - inset), col);
    }
    for i in 0..xs.len().saturating_sub(1) {
        let a = (i * 2) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    Shape::mesh(mesh)
}

/// Ajoute un widget avec un dégradé animé au survol. Le fond « survol » d'egui est rendu
/// transparent pour laisser voir le dégradé, posé derrière le widget (emplacement réservé).
pub fn glow(ui: &mut Ui, rounding: Option<f32>, strength: f32, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let f = theme::fx();
    if !f.hover_gradient {
        return add(ui);
    }
    let slot = ui.painter().add(Shape::Noop);
    let resp = ui
        .scope(|ui| {
            ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
            add(ui)
        })
        .inner;
    let t = anim_bool(ui.ctx(), resp.id.with("glow"), resp.hovered(), 0.18);
    if t > 0.003 {
        let time = ui.ctx().input(|i| i.time);
        let s = if resp.is_pointer_button_down_on() { strength * 1.5 } else { strength };
        ui.painter().set(slot, flow_shape(resp.rect, rounding.unwrap_or(f.r), t, s, 120.0, time));
        if resp.hovered() && f.anim && !f.low {
            ui.ctx().request_repaint();
        }
    }
    resp
}

pub fn button(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> Response {
    glow(ui, None, 1.0, |ui| ui.add(egui::Button::new(text)))
}

pub fn button_w(ui: &mut Ui, b: egui::Button<'_>) -> Response {
    glow(ui, None, 1.0, |ui| ui.add(b))
}

pub fn selectable(ui: &mut Ui, selected: bool, text: impl Into<egui::WidgetText>) -> Response {
    let strength = if selected { 0.6 } else { 1.0 };
    glow(ui, None, strength, |ui| ui.add(egui::SelectableLabel::new(selected, text)))
}

/// Petit bouton-icône sans cadre (◀ ▶ ⬆ ⟳ …).
pub fn icon_btn(ui: &mut Ui, icon: &str, tip: &str, enabled: bool) -> Response {
    let b = egui::Button::new(RichText::new(icon).size(15.0)).frame(false).min_size(vec2(28.0, 26.0));
    glow(ui, None, 1.0, |ui| ui.add_enabled(enabled, b)).on_hover_text(tip)
}

// ───────────────────────── Onglets ─────────────────────────

#[derive(Default)]
pub struct TabOut {
    pub clicked: bool,
    pub close: bool,
    pub middle: bool,
}

/// Onglet en pilule : sélection animée, dégradé au survol, croix de fermeture.
/// `vis` (0..1) : apparition / disparition (largeur + fondu).
pub fn tab(ui: &mut Ui, id: Id, label: &str, selected: bool, closable: bool, vis: f32) -> TabOut {
    let f = theme::fx();
    let ctx = ui.ctx().clone();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE);
    let pad = vec2(11.0, 5.0);
    let close_w = if closable { 20.0 } else { 0.0 };
    let full = vec2(galley.size().x + pad.x * 2.0 + close_w, galley.size().y + pad.y * 2.0);
    let ev = ease_out(vis);
    let (rect, resp) = ui.allocate_exact_size(vec2((full.x * ev).max(1.0), full.y), Sense::click());
    let mut out = TabOut::default();
    if !ui.is_rect_visible(rect) {
        return out;
    }

    let sel_t = anim_bool(&ctx, id.with("sel"), selected, 0.2);
    let hov_t = anim_bool(&ctx, id.with("hov"), resp.hovered(), 0.16);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let a = ev;

    if sel_t > 0.0 {
        painter.rect_filled(rect, f.r, alpha(f.pal.accent, 0.20 * sel_t * a));
        painter.rect_stroke(rect, f.r, Stroke::new(1.0_f32, alpha(f.pal.accent, 0.55 * sel_t * a)));
        let y = rect.bottom() - 2.0;
        let bar = Rect::from_min_max(pos2(rect.left() + 10.0, y - 1.0), pos2(rect.right() - 10.0, y + 1.0));
        painter.rect_filled(bar, 1.0, alpha(f.pal.accent2, 0.9 * sel_t * a));
    }
    if hov_t > 0.0 && f.hover_gradient {
        let time = ctx.input(|i| i.time);
        painter.add(flow_shape(rect, f.r, hov_t * a, 1.0 - 0.45 * sel_t, 110.0, time));
        if f.anim && !f.low {
            ctx.request_repaint();
        }
    }

    let sel_col = if f.dark { f.pal.accent2 } else { f.pal.accent };
    let col = mix(f.pal.text2, sel_col, sel_t).gamma_multiply(a);
    painter.text(pos2(rect.left() + pad.x, rect.center().y), Align2::LEFT_CENTER, label, font, col);

    if closable {
        let cr = Rect::from_center_size(pos2(rect.right() - 6.0 - 8.0, rect.center().y), vec2(16.0, 16.0));
        let cresp = ui.interact(cr, id.with("x"), Sense::click());
        let ch = anim_bool(&ctx, id.with("xh"), cresp.hovered(), 0.12);
        if ch > 0.0 {
            painter.circle_filled(cr.center(), 8.0, alpha(f.pal.danger, 0.25 * ch * a));
        }
        painter.text(
            cr.center(),
            Align2::CENTER_CENTER,
            "✕",
            FontId::proportional(10.5),
            mix(f.pal.muted, f.pal.danger, ch).gamma_multiply(a),
        );
        out.close = cresp.clicked();
    }
    out.clicked = resp.clicked() && !out.close;
    out.middle = resp.middle_clicked();
    out
}

// ───────────────────────── Textes et pastilles ─────────────────────────

/// Texte dont le dégradé accent → accent 2 défile lentement (comme le nom de l'app dans Skript Draft).
pub fn gradient_text(ui: &mut Ui, text: &str, size: f32) {
    let f = theme::fx();
    let t = ui.ctx().input(|i| i.time) as f32;
    let animate = f.anim && !f.low;
    let n = text.chars().count().max(1);
    let mut job = egui::text::LayoutJob::default();
    for (i, ch) in text.chars().enumerate() {
        let mut p = i as f32 / n as f32;
        if animate {
            p += t * 0.22 * f.flow;
        }
        let k = (p * 2.0 * PI).sin() * 0.5 + 0.5;
        let c = mix(f.pal.accent, f.pal.accent2, k);
        job.append(
            &ch.to_string(),
            0.0,
            egui::TextFormat { font_id: FontId::proportional(size), color: c, ..Default::default() },
        );
    }
    ui.label(job);
    if animate {
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
}

/// Petit titre de section en capitales (« ACCÈS RAPIDE »).
pub fn caption(ui: &mut Ui, text: &str) {
    let f = theme::fx();
    ui.label(RichText::new(text.to_uppercase()).size(10.5).strong().color(f.pal.muted));
}

pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    let font = FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color);
    let size = galley.size() + vec2(14.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, size.y * 0.5, alpha(color, 0.18));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, color);
}

// ───────────────────────── Fenêtres animées ─────────────────────────

/// Fenêtre ou menu qui s'ouvre ET se ferme en douceur : on garde les données tant que
/// l'animation de sortie n'est pas terminée.
pub struct Dialog<T> {
    data: Option<T>,
    open: bool,
    from: f32,
    changed: Instant,
}

impl<T> Default for Dialog<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
impl<T> Dialog<T> {
    pub fn new() -> Self {
        Self { data: None, open: false, from: 0.0, changed: Instant::now() }
    }

    fn current(&self) -> f32 {
        let target = if self.open { 1.0 } else { 0.0 };
        let d = dur(0.24);
        if d <= 0.0 {
            return target;
        }
        let p = (self.changed.elapsed().as_secs_f32() / d).clamp(0.0, 1.0);
        self.from + (target - self.from) * p
    }

    /// Ouvre (ou met à jour) en repartant de l'état visuel actuel.
    pub fn open(&mut self, data: T) {
        self.from = self.current();
        self.changed = Instant::now();
        self.open = true;
        self.data = Some(data);
    }

    /// Ouvre en rejouant l'animation depuis le début (ex. nouveau clic droit ailleurs).
    pub fn reopen(&mut self, data: T) {
        self.from = 0.0;
        self.changed = Instant::now();
        self.open = true;
        self.data = Some(data);
    }

    pub fn close(&mut self) {
        if self.open {
            self.from = self.current();
            self.changed = Instant::now();
            self.open = false;
        }
    }

    pub fn is_open(&self) -> bool {
        self.open && self.data.is_some()
    }

    pub fn data(&self) -> Option<&T> {
        self.data.as_ref()
    }

    pub fn data_mut(&mut self) -> Option<&mut T> {
        self.data.as_mut()
    }

    /// Visibilité animée 0..1 ; libère les données quand la fermeture est terminée.
    pub fn visibility(&mut self, ctx: &Context) -> f32 {
        let v = self.current();
        if !self.open && v <= 0.001 {
            self.data = None;
            return 0.0;
        }
        let target = if self.open { 1.0 } else { 0.0 };
        if (v - target).abs() > 0.001 {
            ctx.request_repaint();
        }
        v
    }
}

fn shadow(f: &Fx, dy: f32, blur: f32, a: f32, e: f32) -> Shadow {
    if !f.shadows {
        return Shadow { offset: Vec2::ZERO, blur: 0.0, spread: 0.0, color: Color32::TRANSPARENT };
    }
    let base = if f.dark { a } else { a * 0.45 };
    Shadow { offset: vec2(0.0, dy), blur, spread: 0.0, color: Color32::from_black_alpha((base * e).clamp(0.0, 255.0) as u8) }
}

/// Cadre d'une fenêtre modale (fond quasi opaque, ombre portée).
pub fn window_frame(vis: f32) -> egui::Frame {
    let f = theme::fx();
    let e = ease_out(vis);
    egui::Frame {
        inner_margin: Margin::same(16.0),
        outer_margin: Margin::ZERO,
        rounding: Rounding::same(f.panel_r + 2.0),
        shadow: shadow(&f, 14.0, 40.0, 150.0, e),
        fill: alpha(f.pal.panel, 0.985 * e),
        stroke: Stroke::new(1.0_f32, alpha(f.pal.line_strong, e)),
    }
}

/// Fenêtre centrée : glisse de bas en haut en fondu à l'ouverture, et inversement à la fermeture.
pub fn modal<R>(ctx: &Context, id: &'static str, vis: f32, size: Option<Vec2>, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let e = ease_out(vis);
    let mut w = egui::Window::new(id)
        .order(egui::Order::Foreground)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - e) * 22.0])
        .frame(window_frame(vis));
    if let Some(sz) = size {
        w = w.fixed_size(sz);
    }
    w.show(ctx, |ui| {
        fade_visuals(ui.visuals_mut(), e);
        add(ui)
    })
    .and_then(|r| r.inner)
}

/// Voile sombre derrière une fenêtre modale. Renvoie `true` si on a cliqué dessus
/// (et que `close_on_click` est actif).
pub fn scrim(ctx: &Context, vis: f32, close_on_click: bool) -> bool {
    let e = ease_out(vis);
    let screen = ctx.screen_rect();
    let a = (120.0 * e) as u8;
    let r = egui::Area::new(Id::new("skript_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(close_on_click)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(a));
            resp.clicked()
        });
    close_on_click && r.inner
}

/// Cadre d'un menu contextuel.
pub fn popup_frame(vis: f32) -> egui::Frame {
    let f = theme::fx();
    let e = ease_out(vis);
    egui::Frame {
        inner_margin: Margin::same(5.0),
        outer_margin: Margin::ZERO,
        rounding: Rounding::same(f.r + 4.0),
        shadow: shadow(&f, 8.0, 26.0, 140.0, e),
        fill: alpha(f.pal.panel, 0.975 * e),
        stroke: Stroke::new(1.0_f32, alpha(f.pal.line_strong, e)),
    }
}

/// Cadre d'un panneau flottant vitré.
pub fn panel_frame(f: &Fx, outer: Margin, inner: f32) -> egui::Frame {
    egui::Frame {
        inner_margin: Margin::same(inner),
        outer_margin: outer,
        rounding: Rounding::same(f.panel_r),
        shadow: shadow(f, 6.0, 22.0, 90.0, 1.0),
        fill: alpha(f.pal.panel, f.glass_a),
        stroke: Stroke::new(1.0_f32, f.pal.line),
    }
}

// ───────────────────────── Fond d'écran ─────────────────────────

fn radial(p: &egui::Painter, c: Pos2, rad: f32, col: Color32, a: f32) {
    const N: usize = 36;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, alpha(col, a));
    for (rr, aa) in [(0.5_f32, 0.40_f32), (1.0, 0.0)] {
        for i in 0..N {
            let ang = i as f32 / N as f32 * 2.0 * PI;
            mesh.colored_vertex(c + vec2(ang.cos(), ang.sin()) * (rad * rr), alpha(col, a * aa));
        }
    }
    let n = N as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + j);
        let (a1, b1, a2, b2) = (1 + i, 1 + j, 1 + n + i, 1 + n + j);
        mesh.add_triangle(a1, b1, a2);
        mesh.add_triangle(b1, b2, a2);
    }
    p.add(Shape::mesh(mesh));
}

/// Peint le fond de la fenêtre (derrière les panneaux vitrés).
pub fn paint_background(ctx: &Context, s: &Settings) {
    let f = theme::fx();
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(rect, 0.0, f.pal.bg);

    let time = ctx.input(|i| i.time) as f32;
    let drift = s.bg_animated && f.anim && !f.low;
    let d = |k: f32, ph: f32| if drift { (time * 0.12 * k + ph).sin() * 0.05 } else { 0.0 };
    let (w, h) = (rect.width(), rect.height());
    let big = w.max(h);
    let at = |x: f32, y: f32| pos2(rect.left() + w * x, rect.top() + h * y);
    let (a1, a2) = (f.pal.accent, f.pal.accent2);
    let k = if f.dark { 1.0 } else { 0.8 };

    match s.background {
        Background::Flat => {}
        Background::Aurora => {
            radial(&painter, at(0.12 + d(1.0, 0.0), 0.08 + d(0.8, 1.0)), big * 0.62, a1, 0.30 * k);
            radial(&painter, at(0.92 + d(0.9, 2.0), 0.92 + d(1.1, 3.0)), big * 0.58, a2, 0.24 * k);
            radial(&painter, at(0.62 + d(0.7, 4.0), 0.28 + d(1.0, 5.0)), big * 0.40, a1, 0.10 * k);
        }
        Background::Mesh => {
            radial(&painter, at(0.15 + d(1.0, 0.0), 0.15 + d(0.9, 1.0)), big * 0.50, a1, 0.42 * k);
            radial(&painter, at(0.85 + d(0.8, 2.0), 0.85 + d(1.0, 3.0)), big * 0.52, a2, 0.36 * k);
        }
        Background::Dots => {
            let step = if f.low { 40.0 } else { 26.0 };
            let col = alpha(f.pal.accent, 0.22);
            let mut y = rect.top() + step * 0.5;
            while y < rect.bottom() {
                let mut x = rect.left() + step * 0.5;
                while x < rect.right() {
                    painter.rect_filled(Rect::from_center_size(pos2(x, y), vec2(2.0, 2.0)), 1.0, col);
                    x += step;
                }
                y += step;
            }
        }
        Background::Grid => {
            let step = 32.0;
            let st = Stroke::new(1.0_f32, alpha(f.pal.accent, 0.10));
            let mut x = rect.left();
            while x < rect.right() {
                painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], st);
                x += step;
            }
            let mut y = rect.top();
            while y < rect.bottom() {
                painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], st);
                y += step;
            }
        }
    }
    if drift {
        ctx.request_repaint_after(Duration::from_millis(40));
    }
}
