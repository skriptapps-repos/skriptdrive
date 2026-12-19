//! Mise en page : barre d'outils, barre latérale, panneau(x) avec onglets + fil d'Ariane,
//! panneau d'édition rapide et barre d'état. Panneaux flottants vitrés (style Skript Draft).

use std::path::{Path, PathBuf};

use eframe::egui::{self, vec2, Align, Id, Layout, Margin, RichText, Stroke};

use crate::app::{Pane, SkriptDrive};
use crate::changelog;
use crate::core::drives::Drive;
use crate::core::fs_reader::human_size;
use crate::settings::Settings;
use crate::theme::{self, alpha, mix};
use crate::ui::{file_list, fx, Action};

const GAP: f32 = 8.0;

pub fn show(app: &mut SkriptDrive, ctx: &egui::Context, actions: &mut Vec<Action>) {
    let f = theme::fx();

    // ── Barre d'outils ──
    let m = Margin { left: GAP, right: GAP, top: GAP, bottom: 0.0 };
    egui::TopBottomPanel::top("toolbar").frame(fx::panel_frame(&f, m, 7.0)).show_separator_line(false).show(ctx, |ui| {
        toolbar(ui, app, actions);
    });

    // ── Barre d'état ──
    let m = Margin { left: GAP, right: GAP, top: 0.0, bottom: GAP };
    egui::TopBottomPanel::bottom("status").frame(fx::panel_frame(&f, m, 5.0)).show_separator_line(false).show(ctx, |ui| {
        status_bar(ui, app, actions);
    });

    // ── Barre latérale (glisse + fondu) ──
    let m = Margin { left: GAP, right: 0.0, top: GAP, bottom: GAP };
    egui::SidePanel::left("sidebar")
        .frame(fx::panel_frame(&f, m, 8.0))
        .resizable(true)
        .default_width(220.0)
        .width_range(160.0..=380.0)
        .show_separator_line(false)
        .show_animated(ctx, app.settings.show_sidebar, |ui| sidebar(ui, app, actions));

    // ── Éditeur / visualisateur rapide ──
    let m = Margin { left: GAP, right: GAP, top: GAP, bottom: GAP };
    let numbers = app.settings.editor_numbers;
    egui::SidePanel::right("quick_editor")
        .frame(fx::panel_frame(&f, m, 10.0))
        .resizable(true)
        .default_width(540.0)
        .width_range(320.0..=1400.0)
        .show_separator_line(false)
        .show_animated(ctx, app.editor.open, |ui| app.editor.ui(ui, numbers));

    // ── Panneau(x) de fichiers ──
    egui::CentralPanel::default()
        .frame(egui::Frame::none().inner_margin(Margin::same(GAP)))
        .show(ctx, |ui| {
            let active = app.active_pane;
            let st = &app.settings;
            if app.panes.len() == 1 {
                pane_ui(ui, &mut app.panes[0], 0, st, active == 0, false, actions);
            } else {
                let (l, r) = app.panes.split_at_mut(1);
                ui.columns(2, |cols| {
                    pane_ui(&mut cols[0], &mut l[0], 0, st, active == 0, true, actions);
                    pane_ui(&mut cols[1], &mut r[0], 1, st, active == 1, true, actions);
                });
            }
        });
}

// ───────────────────────── Barre d'outils ─────────────────────────

fn toolbar(ui: &mut egui::Ui, app: &SkriptDrive, actions: &mut Vec<Action>) {
    let f = theme::fx();
    let s = &app.settings;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if let Some(tex) = &app.logo {
            ui.add(egui::Image::from_texture(tex).fit_to_exact_size(vec2(24.0, 24.0)));
        }
        fx::gradient_text(ui, "Skript Drive", 15.5);
        ui.separator();

        if fx::selectable(ui, s.show_sidebar, "☰").on_hover_text("Barre latérale").clicked() {
            actions.push(Action::ToggleSidebar);
        }
        if fx::selectable(ui, app.panes.len() > 1, "▥ Double panneau").clicked() {
            actions.push(Action::ToggleSplit);
        }
        if fx::selectable(ui, s.show_hidden, "👁 Fichiers cachés").clicked() {
            actions.push(Action::ToggleHidden);
        }
        if fx::selectable(ui, app.editor.open, "📝 Éditeur rapide").on_hover_text("Espace sur un fichier").clicked() {
            actions.push(Action::ToggleEditor);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if fx::button(ui, "⚙ Paramètres").on_hover_text("Ctrl+,").clicked() {
                actions.push(Action::OpenSettings);
            }
            let unseen = s.last_seen_version != changelog::VERSION;
            let label = if unseen { "✨ Nouveautés •" } else { "✨ Nouveautés" };
            let b = egui::Button::new(RichText::new(label).color(if unseen { f.pal.accent2 } else { f.pal.text2 }));
            if fx::button_w(ui, b).clicked() {
                actions.push(Action::OpenChangelog);
            }
        });
    });
}

fn status_bar(ui: &mut egui::Ui, app: &SkriptDrive, actions: &mut Vec<Action>) {
    let f = theme::fx();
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
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let b = egui::Button::new(RichText::new(format!("v{}", changelog::VERSION)).small().color(f.pal.muted)).frame(false);
            if fx::button_w(ui, b).on_hover_text("Voir les nouveautés").clicked() {
                actions.push(Action::OpenChangelog);
            }
        });
    });
}

// ───────────────────────── Barre latérale ─────────────────────────

fn sidebar(ui: &mut egui::Ui, app: &SkriptDrive, actions: &mut Vec<Action>) {
    let pane = app.active_pane;
    let cur: &PathBuf = &app.panes[pane].tabs[app.panes[pane].active].path;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(2.0);
        fx::caption(ui, "Accès rapide");
        for (label, path) in &app.quick {
            if fx::selectable(ui, cur == path, label.as_str()).clicked() {
                actions.push(Action::Navigate(pane, path.clone()));
            }
        }

        ui.add_space(10.0);
        fx::caption(ui, "Favoris");
        if app.favorites.is_empty() {
            ui.weak("Clic droit sur un dossier → Ajouter aux favoris");
        }
        for path in &app.favorites {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
            let r = fx::selectable(ui, cur == path, format!("⭐ {name}")).on_hover_text(path.display().to_string());
            if r.clicked() {
                actions.push(Action::Navigate(pane, path.clone()));
            }
            r.context_menu(|ui| {
                let e = fx::appear(ui.ctx(), Id::new("fav_ctx_menu"), 0.16);
                fx::fade_visuals(ui.visuals_mut(), e);
                ui.add_space((1.0 - e) * 6.0);
                if fx::button(ui, "Retirer des favoris").clicked() {
                    actions.push(Action::RemoveFavorite(path.clone()));
                    ui.close_menu();
                }
            });
        }

        ui.add_space(10.0);
        fx::caption(ui, "Disques");
        for d in &app.drives {
            drive_row(ui, d, cur, pane, actions);
        }
    });
}

fn drive_row(ui: &mut egui::Ui, d: &Drive, cur: &Path, pane: usize, actions: &mut Vec<Action>) {
    let f = theme::fx();
    if fx::selectable(ui, cur.starts_with(&d.root), format!("💾 {}", d.root.display())).clicked() {
        actions.push(Action::Navigate(pane, d.root.clone()));
    }
    if d.total > 0 {
        let used = (d.total - d.free.min(d.total)) as f32 / d.total as f32;
        let col = if used > 0.9 {
            f.pal.danger
        } else {
            mix(f.pal.accent, f.pal.warn, ((used - 0.6) / 0.3).clamp(0.0, 1.0))
        };
        ui.add(egui::ProgressBar::new(used).desired_height(5.0).fill(col));
        ui.small(format!("{} libres sur {}", human_size(d.free), human_size(d.total)));
    }
    ui.add_space(4.0);
}

// ───────────────────────── Panneau de fichiers ─────────────────────────

fn breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = path
        .ancestors()
        .filter(|a| !a.as_os_str().is_empty())
        .map(|a| {
            let label = a.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| a.display().to_string());
            (label, a.to_path_buf())
        })
        .collect();
    v.reverse();
    v
}

fn pane_ui(ui: &mut egui::Ui, pane: &mut Pane, idx: usize, st: &Settings, is_active: bool, split: bool, actions: &mut Vec<Action>) {
    let f = theme::fx();
    let mut frame = fx::panel_frame(&f, Margin::ZERO, 8.0);
    if split && is_active {
        frame.stroke = Stroke::new(1.5_f32, alpha(f.pal.accent, 0.75));
    }
    frame.show(ui, |ui| {
        ui.set_min_size(ui.available_size());

        // Un clic n'importe où dans le panneau le rend actif.
        if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect()) {
            actions.push(Action::FocusPane(idx));
        }

        // ── Onglets (apparition / fermeture animées) ──
        let live = pane.tabs.iter().filter(|t| t.closing.is_none()).count();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, tab) in pane.tabs.iter().enumerate() {
                let vis = match tab.closing {
                    Some(c) => 1.0 - fx::progress(c, 0.22),
                    None => fx::progress(tab.born, 0.26),
                };
                if vis < 1.0 {
                    ui.ctx().request_repaint();
                }
                let alive = tab.closing.is_none();
                let id = Id::new(("skript_tab", idx, tab.id));
                let out = fx::tab(ui, id, &tab.title(), i == pane.active && alive, live > 1 && alive, vis);
                if alive {
                    if out.clicked {
                        actions.push(Action::SwitchTab(idx, i));
                    }
                    if out.close || (out.middle && live > 1) {
                        actions.push(Action::CloseTab(idx, i));
                    }
                }
            }
            if fx::icon_btn(ui, "＋", "Nouvel onglet (Ctrl+T)", true).clicked() {
                actions.push(Action::NewTab(idx, None));
            }
        });
        ui.add_space(2.0);

        let active = pane.active;
        let tab = &mut pane.tabs[active];

        // ── Navigation + fil d'Ariane ──
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if fx::icon_btn(ui, "◀", "Précédent (Alt+←)", tab.hist_pos > 0).clicked() {
                actions.push(Action::Back(idx));
            }
            if fx::icon_btn(ui, "▶", "Suivant (Alt+→)", tab.hist_pos + 1 < tab.history.len()).clicked() {
                actions.push(Action::Forward(idx));
            }
            if fx::icon_btn(ui, "⬆", "Dossier parent (Alt+↑)", tab.path.parent().is_some()).clicked() {
                actions.push(Action::Up(idx));
            }
            if fx::icon_btn(ui, "⟳", "Actualiser (F5)", true).clicked() {
                actions.push(Action::Refresh(idx));
            }
            ui.add_space(4.0);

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
                let max_w = (avail - 200.0).max(120.0);
                ui.push_id(("crumbs", idx), |ui| {
                    egui::Frame::none()
                        .fill(f.pal.input)
                        .rounding(egui::Rounding::same(f.r))
                        .stroke(Stroke::new(1.0_f32, f.pal.line))
                        .inner_margin(Margin::symmetric(4.0, 1.0))
                        .show(ui, |ui| {
                            egui::ScrollArea::horizontal().max_width(max_w).stick_to_right(true).auto_shrink([true, true]).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 1.0;
                                    for (i, (label, path)) in crumbs.iter().enumerate() {
                                        if i > 0 {
                                            ui.weak("›");
                                        }
                                        let b = egui::Button::new(label.as_str()).frame(false);
                                        if fx::button_w(ui, b).clicked() {
                                            actions.push(Action::Navigate(idx, path.clone()));
                                        }
                                    }
                                });
                            });
                        });
                });
                if fx::icon_btn(ui, "✎", "Modifier le chemin (Ctrl+L)", true).clicked() {
                    tab.addr_edit = Some(tab.path.display().to_string());
                    tab.addr_focus = true;
                }
            }

            let r = ui.add(egui::TextEdit::singleline(&mut tab.filter).hint_text("🔍 Filtrer…").desired_width(140.0));
            if r.changed() {
                tab.rebuild_view(st.show_hidden);
            }
        });

        ui.add_space(2.0);
        ui.separator();

        // ── Contenu : fondu + glissement à chaque changement de dossier / d'onglet ──
        let p = if f.smooth_list { fx::progress(tab.enter, 0.30) } else { 1.0 };
        if p < 1.0 {
            ui.ctx().request_repaint();
            let e = fx::ease_out(p);
            egui::Frame::none().outer_margin(Margin { left: (1.0 - e) * 22.0, right: 0.0, top: 0.0, bottom: 0.0 }).show(ui, |ui| {
                fx::fade_visuals(ui.visuals_mut(), 0.15 + 0.85 * e);
                file_list::show(ui, tab, idx, st, actions);
            });
        } else {
            file_list::show(ui, tab, idx, st, actions);
        }
    });
}
