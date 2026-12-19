//! Liste de fichiers : table virtualisée (seules les lignes visibles sont dessinées,
//! donc fluide même avec 100 000+ éléments). Dégradé animé au survol, barre d'accent
//! sur les lignes sélectionnées, colonnes configurables.

use eframe::egui::{self, pos2, vec2, Id, Modifiers, Rect, RichText, TextWrapMode};
use egui_extras::{Column, TableBuilder};

use crate::app::Tab;
use crate::core::fs_reader::{human_size, Entry, SortKey};
use crate::settings::{DateFmt, Settings};
use crate::theme;
use crate::ui::{fx, Action};

const HEADER_H: f32 = 26.0;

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

fn fmt_time(secs: i64, fmt: DateFmt) -> String {
    if secs <= 0 {
        return String::new();
    }
    let pattern = match fmt {
        DateFmt::Fr => "%d/%m/%Y %H:%M",
        DateFmt::Iso => "%Y-%m-%d %H:%M",
        DateFmt::Short => "%d/%m/%y",
    };
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|d| d.with_timezone(&chrono::Local).format(pattern).to_string())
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

pub fn show(ui: &mut egui::Ui, tab: &mut Tab, pane: usize, st: &Settings, actions: &mut Vec<Action>) {
    let f = theme::fx();
    let ctx = ui.ctx().clone();

    if let Some(err) = &tab.error {
        ui.add_space(6.0);
        ui.colored_label(f.pal.danger, format!("⚠ {err}"));
        return;
    }
    if tab.loading && tab.entries.is_empty() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement…");
        });
        return;
    }

    let list_rect = ui.available_rect_before_wrap();
    let avail_h = ui.available_height();
    let row_h = st.row_h();
    let mut events: Vec<RowEvent> = Vec::new();

    if tab.view.is_empty() {
        ui.add_space(6.0);
        ui.weak(if tab.entries.is_empty() { "Ce dossier est vide." } else { "Aucun élément ne correspond." });
    } else {
        let sort = tab.sort;
        let mut new_sort: Option<SortKey> = None;

        let mut builder = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::remainder().at_least(180.0).clip(true));
        if st.col_modified {
            builder = builder.column(Column::initial(135.0).at_least(80.0).clip(true));
        }
        if st.col_kind {
            builder = builder.column(Column::initial(110.0).at_least(60.0).clip(true));
        }
        if st.col_size {
            builder = builder.column(Column::initial(90.0).at_least(60.0).clip(true));
        }
        builder = builder.min_scrolled_height(0.0).max_scroll_height(avail_h);
        if let Some(r) = tab.scroll_to.take() {
            builder = builder.scroll_to_row(r, None);
        }

        let (hl_cur, hl_prev, tab_id) = (tab.hl_cur, tab.hl_prev, tab.id);
        let mut hov: Option<usize> = None;
        let clip = Rect::from_min_max(pos2(list_rect.left(), list_rect.top() + HEADER_H), list_rect.max);

        let entries = &tab.entries;
        let view = &tab.view;
        let selected = &tab.selected;

        builder
            .header(HEADER_H, |mut header| {
                for (title, key, on) in [
                    ("Nom", SortKey::Name, true),
                    ("Modifié le", SortKey::Modified, st.col_modified),
                    ("Type", SortKey::Kind, st.col_kind),
                    ("Taille", SortKey::Size, st.col_size),
                ] {
                    if !on {
                        continue;
                    }
                    header.col(|ui| {
                        let active = sort.key == key;
                        let arrow = if active {
                            if sort.ascending {
                                "  ▲"
                            } else {
                                "  ▼"
                            }
                        } else {
                            ""
                        };
                        let col = if active { f.pal.accent2 } else { f.pal.muted };
                        let label = RichText::new(format!("{title}{arrow}")).size(11.5).strong().color(col);
                        if fx::button_w(ui, egui::Button::new(label).frame(false)).clicked() {
                            new_sort = Some(key);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, view.len(), |mut row| {
                    let vi = row.index();
                    let e = &entries[view[vi]];
                    let is_sel = selected.contains(&e.path);
                    row.set_selected(is_sel);

                    let cell = |ui: &mut egui::Ui, text: String, dim: bool| {
                        let mut t = RichText::new(text);
                        if dim {
                            t = t.weak();
                        }
                        ui.add(egui::Label::new(t).wrap_mode(TextWrapMode::Truncate).selectable(false));
                    };
                    row.col(|ui| {
                        let text = if st.show_icons { format!("{} {}", icon(e), e.name) } else { e.name.clone() };
                        cell(ui, text, e.hidden)
                    });
                    if st.col_modified {
                        row.col(|ui| cell(ui, fmt_time(e.modified, st.date_format), true));
                    }
                    if st.col_kind {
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
                    }
                    if st.col_size {
                        row.col(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let s = if e.is_dir { String::new() } else { human_size(e.size) };
                                cell(ui, s, true)
                            });
                        });
                    }

                    let r = row.response();
                    let hovered = r.hovered();
                    if hovered {
                        hov = Some(vi);
                    }

                    // Barre d'accent (sélection) et dégradé animé (survol), posés sur la ligne.
                    let painter = ctx.layer_painter(r.layer_id).with_clip_rect(clip);
                    if is_sel {
                        painter.rect_filled(Rect::from_min_size(r.rect.min, vec2(3.0, r.rect.height())), 1.5, f.pal.accent2);
                    }
                    if f.hover_gradient && (hovered || hl_cur == Some(vi) || hl_prev == Some(vi)) {
                        let t = fx::anim_bool(&ctx, Id::new(("rowfx", tab_id, vi)), hovered, 0.16);
                        if t > 0.003 {
                            let rect = r.rect.shrink2(vec2(3.0, 1.0));
                            let time = ctx.input(|i| i.time);
                            painter.add(fx::flow_shape(rect, 6.0, t, if is_sel { 0.5 } else { 1.0 }, 260.0, time));
                            if hovered && f.anim && !f.low {
                                ctx.request_repaint();
                            }
                        }
                    }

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

        if hov != tab.hl_cur {
            tab.hl_prev = tab.hl_cur;
            tab.hl_cur = hov;
        }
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
