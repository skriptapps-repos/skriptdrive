//! Menu contextuel hybride : actions rapides intégrées (aperçu/édition rapide, terminal,
//! copier le chemin, opérations classiques) + « Plus d'options (Menu Windows) ».
//! S'ouvre et se ferme en glissant + fondu (`ui::fx::Dialog`).

use std::path::{Path, PathBuf};

use eframe::egui::{self, vec2, Align, Layout, RichText};

use crate::theme;
use crate::ui::{fx, Action};

pub struct ContextState {
    pub pos: egui::Pos2,
    pub pane: usize,
    pub target: Option<PathBuf>,
    pub target_is_dir: bool,
    /// Sélection au moment du clic droit.
    pub paths: Vec<PathBuf>,
    /// Dossier affiché dans le panneau.
    pub dir: PathBuf,
}

fn item(ui: &mut egui::Ui, label: &str, shortcut: &str) -> bool {
    let f = theme::fx();
    let mut b = egui::Button::new(label).frame(false).min_size(vec2(ui.available_width(), 26.0));
    if !shortcut.is_empty() {
        b = b.shortcut_text(RichText::new(shortcut).color(f.pal.faint));
    }
    fx::button_w(ui, b).clicked()
}

fn item_enabled(ui: &mut egui::Ui, enabled: bool, label: &str, shortcut: &str) -> bool {
    ui.add_enabled_ui(enabled, |ui| item(ui, label, shortcut)).inner
}

fn sep(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);
}

/// Dessine le menu (`vis` : visibilité animée 0..1, `open` : faux pendant la fermeture).
/// Retourne `true` quand il doit commencer à se fermer.
pub fn show(ctx: &egui::Context, st: &ContextState, vis: f32, open: bool, can_paste: bool, actions: &mut Vec<Action>) -> bool {
    let e = fx::ease_out(vis);
    let screen = ctx.screen_rect();
    let est_h = if st.target.is_some() { 420.0 } else { 270.0 };
    let pos = egui::pos2(
        st.pos.x.min(screen.right() - 280.0).max(screen.left()),
        st.pos.y.min(screen.bottom() - est_h).max(screen.top()) - (1.0 - e) * 8.0,
    );

    let mut chosen: Option<Action> = None;
    let resp = egui::Area::new(egui::Id::new("skript_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            fx::fade_visuals(ui.visuals_mut(), e);
            fx::popup_frame(vis).show(ui, |ui| {
                ui.set_min_width(250.0);
                ui.add_enabled_ui(open, |ui| {
                    ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
                        menu_items(ui, st, can_paste, &mut chosen);
                    });
                });
            });
        });

    let mut close = chosen.is_some();
    if let Some(a) = chosen {
        actions.push(a);
    }
    if open {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if ctx.input(|i| i.pointer.any_pressed()) && !resp.response.contains_pointer() {
            close = true;
        }
    }
    close
}

fn menu_items(ui: &mut egui::Ui, st: &ContextState, can_paste: bool, chosen: &mut Option<Action>) {
    if let Some(t) = &st.target {
        let sel: Vec<PathBuf> = if st.paths.is_empty() { vec![t.clone()] } else { st.paths.clone() };

        if item(ui, "Ouvrir", "Entrée") {
            *chosen = Some(if st.target_is_dir { Action::Navigate(st.pane, t.clone()) } else { Action::Open(t.clone()) });
        }
        if !st.target_is_dir && item(ui, "Aperçu / Édition rapide", "Espace") {
            *chosen = Some(Action::Preview(t.clone()));
        }
        if st.target_is_dir && item(ui, "Ouvrir dans un nouvel onglet", "") {
            *chosen = Some(Action::NewTab(st.pane, Some(t.clone())));
        }
        sep(ui);

        let tdir = if st.target_is_dir {
            t.clone()
        } else {
            t.parent().map(Path::to_path_buf).unwrap_or_else(|| st.dir.clone())
        };
        if item(ui, "Ouvrir un terminal ici", "") {
            *chosen = Some(Action::Terminal(tdir));
        }
        if item(ui, "Copier le chemin", "Ctrl+Maj+C") {
            *chosen = Some(Action::CopyPath(t.display().to_string()));
        }
        sep(ui);

        if item(ui, "Copier", "Ctrl+C") {
            *chosen = Some(Action::Copy(sel.clone()));
        }
        if item(ui, "Couper", "Ctrl+X") {
            *chosen = Some(Action::Cut(sel.clone()));
        }
        if item_enabled(ui, can_paste, "Coller", "Ctrl+V") {
            *chosen = Some(Action::Paste(if st.target_is_dir { t.clone() } else { st.dir.clone() }));
        }
        sep(ui);

        if item_enabled(ui, sel.len() == 1, "Renommer", "F2") {
            *chosen = Some(Action::Rename(t.clone()));
        }
        if item(ui, "Supprimer", "Suppr") {
            *chosen = Some(Action::Delete(sel.clone()));
        }
        if st.target_is_dir && item(ui, "Ajouter aux favoris", "") {
            *chosen = Some(Action::AddFavorite(t.clone()));
        }
        sep(ui);
        if item(ui, "Plus d'options (Menu Windows)", "") {
            *chosen = Some(Action::NativeMenu(sel));
        }
    } else {
        if item(ui, "Actualiser", "F5") {
            *chosen = Some(Action::Refresh(st.pane));
        }
        if item(ui, "Nouveau dossier", "Ctrl+Maj+N") {
            *chosen = Some(Action::NewFolder(st.dir.clone()));
        }
        if item_enabled(ui, can_paste, "Coller", "Ctrl+V") {
            *chosen = Some(Action::Paste(st.dir.clone()));
        }
        sep(ui);
        if item(ui, "Ouvrir un terminal ici", "") {
            *chosen = Some(Action::Terminal(st.dir.clone()));
        }
        if item(ui, "Copier le chemin du dossier", "") {
            *chosen = Some(Action::CopyPath(st.dir.display().to_string()));
        }
        sep(ui);
        if item(ui, "Plus d'options (Menu Windows)", "") {
            *chosen = Some(Action::NativeMenu(vec![st.dir.clone()]));
        }
    }
}
