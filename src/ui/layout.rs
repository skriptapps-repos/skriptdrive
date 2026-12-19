//! Mise en page : barre d'outils, barre latérale, panneau(x) avec onglets + fil d'Ariane,
//! panneau d'édition rapide et barre d'état.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::app::{Pane, SkriptDrive};
use crate::core::drives::Drive;
use crate::core::fs_reader::human_size;
use crate::ui::{file_list, Action};

pub fn show(app: &mut SkriptDrive, ctx: &egui::Context, actions: &mut Vec<Action>) {
    // ── Barre d'outils ──
    egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.selectable_label(app.show_sidebar, "☰").on_hover_text("Barre latérale").clicked() {
                app.show_sidebar = !app.show_sidebar;
            }
            ui.strong("Skript Drive");
            ui.separator();
            if ui.selectable_label(app.panes.len() > 1, "▥ Double panneau").clicked() {
                actions.push(Action::ToggleSplit);
            }
            let mut sh = app.show_hidden;
            if ui.checkbox(&mut sh, "Fichiers cachés").changed() {
                actions.push(Action::ToggleHidden);
            }
            if ui.selectable_label(app.editor.open, "📝 Éditeur rapide").on_hover_text("Espace sur un fichier").clicked() {
                actions.push(Action::ToggleEditor);
            }
        });
    });

    // ── Barre d'état ──
    egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let p = &app.panes[app.active_pane];
            let t = &p.tabs[p.active];
            ui.label(format!("{} élément(s)", t.view.len()));
            if !t.selected.is_empty() {
                ui.separator();
                ui.label(format!("{} sélectionné(s)", t.selected.len()));
            }
            if !app.status.is_empty() {
                ui.separator();
                ui.label(app.status.as_str());
            }
            if app.tasks_running > 0 {
                ui.separator();
                ui.spinner();
                ui.label(format!("{} tâche(s) en cours", app.tasks_running));
            }
        });
    });

    // ── Barre latérale ──
    if app.show_sidebar {
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(210.0)
            .width_range(150.0..=380.0)
            .show(ctx, |ui| sidebar(ui, app, actions));
    }

    // ── Éditeur / visualisateur rapide ──
    if app.editor.open {
        egui::SidePanel::right("quick_editor")
            .resizable(true)
            .default_width(540.0)
            .width_range(320.0..=1400.0)
            .show(ctx, |ui| app.editor.ui(ui));
    }

    // ── Panneau(x) de fichiers ──
    egui::CentralPanel::default().show(ctx, |ui| {
        let active = app.active_pane;
        let sh = app.show_hidden;
        if app.panes.len() == 1 {
            pane_ui(ui, &mut app.panes[0], 0, sh, actions);
        } else {
            let (l, r) = app.panes.split_at_mut(1);
            ui.columns(2, |cols| {
                pane_ui(&mut cols[0], &mut l[0], 0, sh, actions);
                pane_ui(&mut cols[1], &mut r[0], 1, sh, actions);
            });
            let _ = active;
        }
    });
}

fn sidebar(ui: &mut egui::Ui, app: &SkriptDrive, actions: &mut Vec<Action>) {
    let pane = app.active_pane;
    let cur: &PathBuf = &app.panes[pane].tabs[app.panes[pane].active].path;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(4.0);
        ui.strong("Accès rapide");
        for (label, path) in &app.quick {
            if ui.selectable_label(cur == path, label.as_str()).clicked() {
                actions.push(Action::Navigate(pane, path.clone()));
            }
        }

        ui.add_space(8.0);
        ui.strong("Favoris");
        if app.favorites.is_empty() {
            ui.weak("Clic droit sur un dossier → Ajouter aux favoris");
        }
        for path in &app.favorites {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
            let r = ui.selectable_label(cur == path, format!("⭐ {name}")).on_hover_text(path.display().to_string());
            if r.clicked() {
                actions.push(Action::Navigate(pane, path.clone()));
            }
            r.context_menu(|ui| {
                if ui.button("Retirer des favoris").clicked() {
                    actions.push(Action::RemoveFavorite(path.clone()));
                    ui.close_menu();
                }
            });
        }

        ui.add_space(8.0);
        ui.strong("Disques");
        for d in &app.drives {
            drive_row(ui, d, cur, pane, actions);
        }
    });
}

fn drive_row(ui: &mut egui::Ui, d: &Drive, cur: &Path, pane: usize, actions: &mut Vec<Action>) {
    if ui.selectable_label(cur.starts_with(&d.root), format!("💾 {}", d.root.display())).clicked() {
        actions.push(Action::Navigate(pane, d.root.clone()));
    }
    if d.total > 0 {
        let used = (d.total - d.free.min(d.total)) as f32 / d.total as f32;
        ui.add(egui::ProgressBar::new(used).desired_height(5.0));
        ui.small(format!("{} libres sur {}", human_size(d.free), human_size(d.total)));
    }
    ui.add_space(4.0);
}

fn breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = path
        .ancestors()
        .filter(|a| !a.as_os_str().is_empty())
        .map(|a| {
            let label = a
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| a.display().to_string());
            (label, a.to_path_buf())
        })
        .collect();
    v.reverse();
    v
}

fn pane_ui(ui: &mut egui::Ui, pane: &mut Pane, idx: usize, show_hidden: bool, actions: &mut Vec<Action>) {
    // Un clic n'importe où dans le panneau le rend actif.
    if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect()) {
        actions.push(Action::FocusPane(idx));
    }

    // ── Onglets ──
    ui.horizontal(|ui| {
        let n = pane.tabs.len();
        for (i, tab) in pane.tabs.iter().enumerate() {
            let r = ui.selectable_label(i == pane.active, tab.title());
            if r.clicked() {
                actions.push(Action::SwitchTab(idx, i));
            }
            if r.middle_clicked() && n > 1 {
                actions.push(Action::CloseTab(idx, i));
            }
            if n > 1 && ui.small_button("✕").on_hover_text("Fermer l'onglet").clicked() {
                actions.push(Action::CloseTab(idx, i));
            }
            ui.add_space(4.0);
        }
        if ui.small_button("＋").on_hover_text("Nouvel onglet (Ctrl+T)").clicked() {
            actions.push(Action::NewTab(idx, None));
        }
    });

    let active = pane.active;
    let tab = &mut pane.tabs[active];

    // ── Navigation + fil d'Ariane ──
    ui.horizontal(|ui| {
        if ui.add_enabled(tab.hist_pos > 0, egui::Button::new("◀")).on_hover_text("Précédent (Alt+←)").clicked() {
            actions.push(Action::Back(idx));
        }
        if ui.add_enabled(tab.hist_pos + 1 < tab.history.len(), egui::Button::new("▶")).on_hover_text("Suivant (Alt+→)").clicked() {
            actions.push(Action::Forward(idx));
        }
        if ui.add_enabled(tab.path.parent().is_some(), egui::Button::new("⬆")).on_hover_text("Dossier parent (Alt+↑)").clicked() {
            actions.push(Action::Up(idx));
        }
        if ui.button("⟳").on_hover_text("Actualiser (F5)").clicked() {
            actions.push(Action::Refresh(idx));
        }

        let avail = ui.available_width();

        if tab.addr_edit.is_some() {
            let w = (avail - 170.0).max(120.0);
            let edit = tab.addr_edit.as_mut().unwrap();
            let r = ui.add(egui::TextEdit::singleline(&mut *edit).desired_width(w));
            if tab.addr_focus {
                r.request_focus();
                tab.addr_focus = false;
            }
            if r.lost_focus() {
                let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                let text = edit.trim().trim_matches('"').to_string();
                tab.addr_edit = None;
                if enter && !esc && !text.is_empty() {
                    actions.push(Action::Navigate(idx, PathBuf::from(text)));
                }
            }
        } else {
            let crumbs = breadcrumbs(&tab.path);
            let max_w = (avail - 190.0).max(120.0);
            ui.push_id(("crumbs", idx), |ui| {
                egui::ScrollArea::horizontal().max_width(max_w).stick_to_right(true).auto_shrink([true, true]).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (i, (label, path)) in crumbs.iter().enumerate() {
                            if i > 0 {
                                ui.weak("›");
                            }
                            if ui.add(egui::Button::new(label.as_str()).frame(false)).clicked() {
                                actions.push(Action::Navigate(idx, path.clone()));
                            }
                        }
                    });
                });
            });
            if ui.small_button("✎").on_hover_text("Modifier le chemin (Ctrl+L)").clicked() {
                tab.addr_edit = Some(tab.path.display().to_string());
                tab.addr_focus = true;
            }
        }

        let r = ui.add(egui::TextEdit::singleline(&mut tab.filter).hint_text("Filtrer…").desired_width(140.0));
        if r.changed() {
            tab.rebuild_view(show_hidden);
        }
    });

    ui.separator();
    file_list::show(ui, tab, idx, actions);
}
