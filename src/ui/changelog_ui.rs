//! Fenêtre « Nouveautés » : affiche `CHANGELOG.md` (voir `crate::changelog`).

use eframe::egui::{self, vec2, Align, Layout, Margin, RichText, Rounding, Stroke, TextureHandle};

use crate::changelog::{self, Kind, Release};
use crate::theme::{self, alpha};
use crate::ui::fx;

/// Dessine la fenêtre. Renvoie `true` quand l'utilisateur veut la fermer.
pub fn show(ctx: &egui::Context, releases: &[Release], logo: Option<&TextureHandle>, vis: f32, open: bool) -> bool {
    let f = theme::fx();
    let mut close = fx::scrim(ctx, vis, open);
    let screen = ctx.screen_rect();
    let size = vec2(640.0_f32.min(screen.width() - 40.0), 580.0_f32.min(screen.height() - 60.0));

    fx::modal(ctx, "skript_changelog", vis, Some(size), |ui| {
        ui.horizontal(|ui| {
            if let Some(t) = logo {
                ui.add(egui::Image::from_texture(t).fit_to_exact_size(vec2(36.0, 36.0)));
            }
            ui.vertical(|ui| {
                fx::gradient_text(ui, "Nouveautés", 21.0);
                ui.label(RichText::new(format!("Skript Drive {}", changelog::VERSION)).small().color(f.pal.muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if fx::icon_btn(ui, "✕", "Fermer (Échap)", true).clicked() {
                    close = true;
                }
            });
        });
        ui.separator();

        let h = (ui.available_height() - 52.0).max(120.0);
        egui::ScrollArea::vertical().max_height(h).auto_shrink([false, false]).show(ui, |ui| {
            for (i, r) in releases.iter().enumerate() {
                release_card(ui, r, i == 0);
            }
        });

        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if fx::button(ui, RichText::new("  C'est parti !  ").strong()).clicked() {
                close = true;
            }
        });
    });
    close
}

fn release_card(ui: &mut egui::Ui, r: &Release, latest: bool) {
    let f = theme::fx();
    let new_col = if f.dark { f.pal.accent2 } else { f.pal.accent };
    egui::Frame::none()
        .fill(alpha(f.pal.soft, 0.7))
        .rounding(Rounding::same(f.r + 4.0))
        .stroke(Stroke::new(1.0_f32, f.pal.line))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("v{}", r.version)).strong().size(17.0).color(new_col));
                if latest {
                    fx::pill(ui, "Actuelle", f.pal.ok);
                }
                if !r.date.is_empty() {
                    ui.label(RichText::new(&r.date).small().color(f.pal.muted));
                }
            });
            if !r.title.is_empty() {
                ui.label(RichText::new(&r.title).strong());
            }
            for s in &r.sections {
                ui.add_space(8.0);
                let color = match s.kind {
                    Kind::New => new_col,
                    Kind::Improved => f.pal.ok,
                    Kind::Fixed => f.pal.warn,
                };
                fx::pill(ui, s.kind.label(), color);
                ui.add_space(2.0);
                for it in &s.items {
                    ui.label(format!("•  {it}"));
                }
            }
        });
    ui.add_space(10.0);
}
