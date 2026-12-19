//! Liste de fichiers : table virtualisée (seules les lignes visibles sont dessinées,
//! donc fluide même avec 100 000+ éléments).

use eframe::egui::{self, Color32, Modifiers, RichText, TextWrapMode};
use egui_extras::{Column, TableBuilder};

use crate::app::Tab;
use crate::core::fs_reader::{human_size, Entry, SortKey};
use crate::ui::Action;

const ROW_H: f32 = 22.0;
const HEADER_H: f32 = 24.0;

enum RowEvent {
    Click(usize, Modifiers),
    Double(usize),
    Context(usize),
}

fn icon(e: &Entry) -> &'static str {
    if e.is_dir {
        return "📁";
    }
    match e.ext().as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" | "svg" => "📷",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" => "📦",
        "exe" | "msi" | "bat" | "cmd" | "com" | "dll" => "⚙",
        "rs" | "py" | "js" | "ts" | "c" | "h" | "cpp" | "cs" | "java" | "go" | "json" | "toml" | "yaml" | "yml"
        | "md" | "txt" | "html" | "css" | "xml" | "sh" | "ps1" | "log" | "ini" | "cfg" => "📝",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => "🎵",
        "mp4" | "mkv" | "avi" | "mov" | "webm" => "🎬",
        "pdf" => "📕",
        _ => "📄",
    }
}

fn fmt_time(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_default()
}

fn select(tab: &mut Tab, vi: usize, m: Modifiers, actions: &mut Vec<Action>) {
    let (path, is_dir) = {
        let e = &tab.entries[tab.view[vi]];
        (e.path.clone(), e.is_dir)
    };
    if m.shift && !tab.view.is_empty() {
        let a = tab.anchor.unwrap_or(vi).min(tab.view.len() - 1);
        let (lo, hi) = (a.min(vi), a.max(vi));
        if !m.command {
            tab.selected.clear();
        }
        for i in lo..=hi {
            tab.selected.insert(tab.entries[tab.view[i]].path.clone());
        }
    } else if m.command {
        if !tab.selected.remove(&path) {
            tab.selected.insert(path);
        }
        tab.anchor = Some(vi);
    } else {
        tab.selected.clear();
        tab.selected.insert(path.clone());
        tab.anchor = Some(vi);
        if !is_dir {
            actions.push(Action::Follow(path));
        }
    }
}

pub fn show(ui: &mut egui::Ui, tab: &mut Tab, pane: usize, actions: &mut Vec<Action>) {
    let ctx = ui.ctx().clone();

    if let Some(err) = &tab.error {
        ui.colored_label(Color32::from_rgb(240, 110, 110), format!("⚠ {err}"));
        return;
    }
    if tab.loading && tab.entries.is_empty() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement…");
        });
        return;
    }

    let list_rect = ui.available_rect_before_wrap();
    let avail_h = ui.available_height();
    let mut events: Vec<RowEvent> = Vec::new();

    if tab.view.is_empty() {
        ui.weak(if tab.entries.is_empty() { "Ce dossier est vide." } else { "Aucun élément ne correspond." });
    } else {
        let sort = tab.sort;
        let mut new_sort: Option<SortKey> = None;

        let mut builder = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::remainder().at_least(180.0).clip(true))
            .column(Column::initial(135.0).at_least(80.0).clip(true))
            .column(Column::initial(110.0).at_least(60.0).clip(true))
            .column(Column::initial(90.0).at_least(60.0).clip(true))
            .min_scrolled_height(0.0)
            .max_scroll_height(avail_h);
        if let Some(r) = tab.scroll_to.take() {
            builder = builder.scroll_to_row(r, None);
        }

        let entries = &tab.entries;
        let view = &tab.view;
        let selected = &tab.selected;

        builder
            .header(HEADER_H, |mut header| {
                for (title, key) in [
                    ("Nom", SortKey::Name),
                    ("Modifié le", SortKey::Modified),
                    ("Type", SortKey::Kind),
                    ("Taille", SortKey::Size),
                ] {
                    header.col(|ui| {
                        let arrow = if sort.key == key {
                            if sort.ascending {
                                " ▲"
                            } else {
                                " ▼"
                            }
                        } else {
                            ""
                        };
                        if ui.add(egui::Button::new(format!("{title}{arrow}")).frame(false)).clicked() {
                            new_sort = Some(key);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_H, view.len(), |mut row| {
                    let vi = row.index();
                    let e = &entries[view[vi]];
                    row.set_selected(selected.contains(&e.path));

                    let cell = |ui: &mut egui::Ui, text: String, dim: bool| {
                        let mut t = RichText::new(text);
                        if dim {
                            t = t.weak();
                        }
                        ui.add(egui::Label::new(t).wrap_mode(TextWrapMode::Truncate).selectable(false));
                    };
                    row.col(|ui| cell(ui, format!("{} {}", icon(e), e.name), e.hidden));
                    row.col(|ui| cell(ui, fmt_time(e.modified), true));
                    row.col(|ui| {
                        let kind = if e.is_dir {
                            "Dossier".to_string()
                        } else {
                            let x = e.ext();
                            if x.is_empty() {
                                "Fichier".to_string()
                            } else {
                                format!("Fichier {}", x.to_uppercase())
                            }
                        };
                        cell(ui, kind, true)
                    });
                    row.col(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let s = if e.is_dir { String::new() } else { human_size(e.size) };
                            cell(ui, s, true)
                        });
                    });

                    let r = row.response();
                    if r.double_clicked() {
                        events.push(RowEvent::Double(vi));
                    } else if r.clicked() {
                        events.push(RowEvent::Click(vi, ctx.input(|i| i.modifiers)));
                    }
                    if r.secondary_clicked() {
                        events.push(RowEvent::Context(vi));
                    }
                });
            });

        if let Some(k) = new_sort {
            actions.push(Action::Sort(pane, k));
        }
    }

    // ── Application des événements de lignes ──
    let row_hit = !events.is_empty();
    let pos = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(egui::Pos2::ZERO);
    for ev in events {
        match ev {
            RowEvent::Click(vi, m) => select(tab, vi, m, actions),
            RowEvent::Double(vi) => {
                let e = &tab.entries[tab.view[vi]];
                actions.push(if e.is_dir { Action::Navigate(pane, e.path.clone()) } else { Action::Open(e.path.clone()) });
            }
            RowEvent::Context(vi) => {
                let p = tab.entries[tab.view[vi]].path.clone();
                actions.push(Action::ShowContext { pane, target: Some(p), pos });
            }
        }
    }

    // ── Clic dans le vide : menu « fond » (clic droit) ou désélection (clic gauche) ──
    if !row_hit {
        let (primary, secondary) = ctx.input(|i| (i.pointer.primary_clicked(), i.pointer.secondary_clicked()));
        if (primary || secondary)
            && list_rect.contains(pos)
            && pos.y > list_rect.top() + HEADER_H + 6.0
            && ctx.layer_id_at(pos) == Some(ui.layer_id())
        {
            if secondary {
                actions.push(Action::ShowContext { pane, target: None, pos });
            } else {
                tab.selected.clear();
                tab.anchor = None;
            }
        }
    }
}
