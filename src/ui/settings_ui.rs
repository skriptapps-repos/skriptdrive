//! Fenêtre Paramètres : catégories à gauche, réglages à droite, enregistrement automatique.
//! Le changement de catégorie joue un fondu de sortie puis une entrée glissée + fondue.

use std::time::Instant;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontId, Layout, Margin, RichText, Rounding, Sense, Stroke, TextureHandle, Ui,
};

use crate::changelog;
use crate::settings::{Background, Choice, Settings};
use crate::theme::{self, alpha, mix, ACCENTS, PRESETS};
use crate::ui::{fx, Action};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Appearance,
    Animations,
    Performance,
    Files,
    Editor,
    About,
}

impl Page {
    const ALL: [Page; 6] = [Page::Appearance, Page::Animations, Page::Performance, Page::Files, Page::Editor, Page::About];

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => "Apparence",
            Page::Animations => "Animations",
            Page::Performance => "Performance",
            Page::Files => "Fichiers",
            Page::Editor => "Éditeur rapide",
            Page::About => "À propos",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Page::Appearance => "🎨",
            Page::Animations => "✨",
            Page::Performance => "⚡",
            Page::Files => "📁",
            Page::Editor => "📝",
            Page::About => "ℹ",
        }
    }
}

pub struct State {
    page: Page,
    prev: Option<Page>,
    since: Instant,
    scale_edit: f32,
    confirm_reset: bool,
}

impl State {
    pub fn new(s: &Settings) -> Self {
        Self { page: Page::Appearance, prev: None, since: Instant::now(), scale_edit: s.ui_scale, confirm_reset: false }
    }

    /// À appeler à l'ouverture de la fenêtre.
    pub fn on_open(&mut self, s: &Settings) {
        self.scale_edit = s.ui_scale;
        self.confirm_reset = false;
    }

    fn go(&mut self, p: Page) {
        if p != self.page {
            self.prev = Some(self.page);
            self.page = p;
            self.since = Instant::now();
        }
    }
}

// ───────────────────────── Fenêtre ─────────────────────────

/// Renvoie `true` quand la fenêtre doit se fermer.
pub fn show(
    ctx: &egui::Context,
    st: &mut State,
    s: &mut Settings,
    launch: &Settings,
    logo: Option<&TextureHandle>,
    vis: f32,
    open: bool,
    actions: &mut Vec<Action>,
) -> bool {
    let f = theme::fx();
    let mut close = fx::scrim(ctx, vis, open);
    let screen = ctx.screen_rect();
    let size = vec2(900.0_f32.min(screen.width() - 40.0), 620.0_f32.min(screen.height() - 60.0));

    fx::modal(ctx, "skript_settings", vis, Some(size), |ui| {
        // ── En-tête ──
        ui.horizontal(|ui| {
            fx::gradient_text(ui, "Paramètres", 21.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if fx::icon_btn(ui, "✕", "Fermer (Échap)", true).clicked() {
                    close = true;
                }
            });
        });
        ui.separator();

        let body_h = (ui.available_height() - 44.0).max(150.0);
        ui.horizontal_top(|ui| {
            // ── Navigation ──
            ui.allocate_ui_with_layout(vec2(168.0, body_h), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(168.0);
                for p in Page::ALL {
                    let sel = p == st.page;
                    let r = fx::glow(ui, None, if sel { 0.6 } else { 1.0 }, |ui| {
                        ui.add_sized(vec2(168.0, 30.0), egui::SelectableLabel::new(sel, format!("{}  {}", p.icon(), p.label())))
                    });
                    if r.clicked() {
                        st.go(p);
                    }
                }
            });
            ui.separator();

            // ── Contenu ──
            let w = ui.available_width();
            ui.allocate_ui_with_layout(vec2(w, body_h), Layout::top_down(Align::LEFT), |ui| {
                let p = fx::progress(st.since, 0.38);
                let leaving = st.prev.filter(|_| p < 0.4);
                let (page, e, dx) = match leaving {
                    Some(prev) => (prev, 1.0 - fx::ease_out(p / 0.4), 0.0),
                    None => {
                        let e = fx::ease_out(((p - 0.4) / 0.6).clamp(0.0, 1.0));
                        (st.page, e, (1.0 - e) * 26.0)
                    }
                };
                if p < 1.0 {
                    ui.ctx().request_repaint();
                }
                egui::Frame::none().outer_margin(Margin { left: dx, right: 0.0, top: 0.0, bottom: 0.0 }).show(ui, |ui| {
                    fx::fade_visuals(ui.visuals_mut(), e);
                    egui::ScrollArea::vertical().max_height(body_h).auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().slider_width = 200.0;
                        ui.add_enabled_ui(leaving.is_none(), |ui| page_content(ui, page, st, s, logo, actions));
                    });
                });
            });
        });

        // ── Pied ──
        ui.separator();
        ui.horizontal(|ui| {
            if s.needs_restart(launch) {
                ui.label(RichText::new("↻ Un redémarrage est nécessaire pour appliquer certains réglages.").color(f.pal.warn));
                if fx::button(ui, "Redémarrer maintenant").clicked() {
                    actions.push(Action::Restart);
                }
            } else {
                ui.label(RichText::new("Les modifications sont enregistrées automatiquement.").small().color(f.pal.muted));
            }
        });
    });
    close
}

// ───────────────────────── Aides de mise en forme ─────────────────────────

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(12.0);
    fx::caption(ui, title);
    ui.add_space(4.0);
}

fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    let f = theme::fx();
    egui::Frame::none()
        .fill(alpha(f.pal.soft, 0.55))
        .rounding(Rounding::same(f.r + 3.0))
        .stroke(Stroke::new(1.0_f32, f.pal.line))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            egui::Grid::new(id).num_columns(2).min_col_width(230.0).spacing(vec2(24.0, 12.0)).show(ui, add);
        });
}

/// Libellé + aide, dans la colonne de gauche d'une grille.
fn lab(ui: &mut Ui, label: &str, hint: &str) {
    let f = theme::fx();
    ui.vertical(|ui| {
        ui.label(RichText::new(label).strong());
        if !hint.is_empty() {
            ui.label(RichText::new(hint).small().color(f.pal.muted));
        }
    });
}

fn restart_tag(ui: &mut Ui) {
    ui.label(RichText::new("↻ redémarrage").small().color(theme::fx().pal.warn));
}

/// Sélecteur segmenté pour un enum `Choice`.
fn seg<T: Choice>(ui: &mut Ui, cur: &mut T) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for &v in T::ALL {
            if fx::selectable(ui, *cur == v, v.label()).clicked() && *cur != v {
                *cur = v;
                changed = true;
            }
        }
    });
    changed
}

fn preset_card(ui: &mut Ui, p: &theme::Preset, selected: bool) -> egui::Response {
    let f = theme::fx();
    let pal = theme::palette_for(p.mode, p.accent, p.accent2, false);
    let (rect, resp) = ui.allocate_exact_size(vec2(128.0, 60.0), Sense::click());
    let hov = fx::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let rr = f.r + 2.0;
    let painter = ui.painter();
    painter.rect_filled(rect, rr, pal.bg);
    let bar = egui::Rect::from_min_max(pos2(rect.left() + 6.0, rect.bottom() - 22.0), pos2(rect.right() - 6.0, rect.bottom() - 6.0));
    painter.rect_filled(bar, rr - 2.0, pal.panel);
    let c = pos2(rect.left() + 18.0, rect.top() + 16.0);
    painter.circle_filled(c, 7.0, pal.accent);
    painter.circle_filled(c + vec2(15.0, 0.0), 7.0, pal.accent2);
    painter.text(
        pos2(rect.left() + 12.0, bar.center().y),
        Align2::LEFT_CENTER,
        p.name,
        FontId::proportional(11.0),
        pal.text,
    );
    if hov > 0.0 {
        painter.add(fx::flow_shape(rect, rr, hov, 0.8, 110.0, ui.ctx().input(|i| i.time)));
    }
    let ring = if selected { f.pal.accent2 } else { mix(f.pal.line, f.pal.accent, hov) };
    painter.rect_stroke(rect, rr, Stroke::new(if selected { 2.0_f32 } else { 1.0 }, ring));
    resp
}

fn accent_chip(ui: &mut Ui, a: [u8; 3], b: [u8; 3], name: &str, selected: bool) -> egui::Response {
    let f = theme::fx();
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let hov = fx::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let (ca, cb) = (Color32::from_rgb(a[0], a[1], a[2]), Color32::from_rgb(b[0], b[1], b[2]));
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 10.0 + 2.0 * hov, ca);
    painter.circle_filled(rect.center() + vec2(4.5, 4.5), 5.0, cb);
    if selected {
        painter.circle_stroke(rect.center(), 13.0, Stroke::new(2.0_f32, f.pal.text));
    }
    resp.on_hover_text(name)
}

// ───────────────────────── Pages ─────────────────────────

fn page_content(ui: &mut Ui, page: Page, st: &mut State, s: &mut Settings, logo: Option<&TextureHandle>, actions: &mut Vec<Action>) {
    match page {
        Page::Appearance => appearance(ui, st, s),
        Page::Animations => animations(ui, s),
        Page::Performance => performance(ui, s),
        Page::Files => files(ui, s),
        Page::Editor => editor(ui, s),
        Page::About => about(ui, st, s, logo, actions),
    }
}

fn appearance(ui: &mut Ui, st: &mut State, s: &mut Settings) {
    let f = theme::fx();

    section(ui, "Thèmes prédéfinis");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for p in PRESETS {
            if preset_card(ui, p, s.preset == p.id).clicked() {
                p.apply(s);
            }
        }
    });

    section(ui, "Mode et couleurs");
    grid(ui, "set_colors", |ui| {
        lab(ui, "Mode", "Clair, sombre ou noir pur (écrans OLED)");
        if seg(ui, &mut s.mode) {
            s.preset = "custom".into();
        }
        ui.end_row();

        lab(ui, "Couleur d'accent", "Palette de départ : l'icône Skript Drive");
        ui.horizontal_wrapped(|ui| {
            for (name, a, b) in ACCENTS {
                if accent_chip(ui, *a, *b, name, s.accent == *a && s.accent2 == *b).clicked() {
                    s.accent = *a;
                    s.accent2 = *b;
                    s.preset = "custom".into();
                }
            }
        });
        ui.end_row();

        lab(ui, "Couleurs personnalisées", "Accent principal et secondaire du dégradé");
        ui.horizontal(|ui| {
            let c1 = ui.color_edit_button_srgb(&mut s.accent).changed();
            let c2 = ui.color_edit_button_srgb(&mut s.accent2).changed();
            if c1 || c2 {
                s.preset = "custom".into();
            }
        });
        ui.end_row();

        lab(ui, "Contraste élevé", "Bordures et textes secondaires renforcés");
        ui.checkbox(&mut s.high_contrast, "");
        ui.end_row();
    });

    section(ui, "Verre et reliefs");
    grid(ui, "set_glass", |ui| {
        lab(ui, "Niveau de verre", "Transparence des panneaux sur le fond");
        seg(ui, &mut s.glass);
        ui.end_row();

        lab(ui, "Arrondi des coins", "");
        seg(ui, &mut s.radius);
        ui.end_row();

        lab(ui, "Ombres portées", "");
        ui.checkbox(&mut s.shadows, "");
        ui.end_row();

        lab(ui, "Fond d'écran", "Motif derrière les panneaux");
        seg(ui, &mut s.background);
        ui.end_row();

        lab(ui, "Fond animé", "Les halos dérivent lentement (consomme un peu plus)");
        ui.add_enabled(s.background != Background::Flat, egui::Checkbox::new(&mut s.bg_animated, ""));
        ui.end_row();
    });

    section(ui, "Texte et densité");
    grid(ui, "set_text", |ui| {
        lab(ui, "Police de l'interface", "");
        seg(ui, &mut s.ui_font);
        ui.end_row();

        lab(ui, "Taille du texte", "");
        ui.add(egui::Slider::new(&mut s.font_size, 10.0..=20.0).step_by(0.5).suffix(" px"));
        ui.end_row();

        lab(ui, "Échelle de l'interface", "Appliquée au relâchement du curseur");
        let r = ui.add(egui::Slider::new(&mut st.scale_edit, 0.75..=2.0).step_by(0.05).fixed_decimals(2).prefix("× "));
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            s.ui_scale = st.scale_edit;
        }
        ui.end_row();

        lab(ui, "Densité", "Espacement des éléments et hauteur des lignes");
        seg(ui, &mut s.density);
        ui.end_row();
    });
    let _ = f;
}

fn animations(ui: &mut Ui, s: &mut Settings) {
    section(ui, "Animations");
    grid(ui, "set_anim", |ui| {
        lab(ui, "Animations activées", "Glissement et fondu des menus, fenêtres, onglets et panneaux");
        ui.checkbox(&mut s.animations, "");
        ui.end_row();

        lab(ui, "Vitesse", "");
        ui.add_enabled_ui(s.animations, |ui| seg(ui, &mut s.anim_speed));
        ui.end_row();

        lab(ui, "Transition de la liste", "Fondu et glissement en changeant de dossier ou d'onglet");
        ui.checkbox(&mut s.smooth_list, "");
        ui.end_row();
    });

    section(ui, "Dégradés au survol");
    grid(ui, "set_grad", |ui| {
        lab(ui, "Dégradé en mouvement", "Boutons, onglets, lignes de fichiers, menus");
        ui.checkbox(&mut s.hover_gradient, "");
        ui.end_row();

        lab(ui, "Intensité", "");
        ui.add(egui::Slider::new(&mut s.gradient_intensity, 0.1..=1.0).fixed_decimals(2));
        ui.end_row();

        lab(ui, "Vitesse du défilement", "");
        ui.add(egui::Slider::new(&mut s.gradient_speed, 0.2..=3.0).fixed_decimals(2));
        ui.end_row();

        lab(ui, "Aperçu", "Survolez ces boutons");
        ui.horizontal(|ui| {
            fx::button(ui, "Bouton");
            fx::selectable(ui, false, "Élément");
            fx::selectable(ui, true, "Sélectionné");
        });
        ui.end_row();
    });
}

fn performance(ui: &mut Ui, s: &mut Settings) {
    let f = theme::fx();
    section(ui, "Performance graphique");
    grid(ui, "set_perf", |ui| {
        lab(ui, "Mode de rendu", "Performance : dégradés simplifiés, sans ombres ni fond animé");
        seg(ui, &mut s.perf_mode);
        ui.end_row();

        lab(ui, "Synchronisation verticale", "Évite le tearing, plafonne aux Hz de l'écran");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.vsync, "");
            restart_tag(ui);
        });
        ui.end_row();

        lab(ui, "Anticrénelage (MSAA ×4)", "Bords plus lisses, un peu plus de GPU");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.msaa, "");
            restart_tag(ui);
        });
        ui.end_row();
    });

    section(ui, "Performance brute");
    grid(ui, "set_raw", |ui| {
        lab(ui, "Threads de lecture / tri", "0 = automatique (un par cœur logique)");
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut s.threads, 0..=64));
            restart_tag(ui);
        });
        ui.end_row();

        lab(ui, "Actualisation des disques", "Intervalle de relecture de l'espace libre");
        ui.add(egui::Slider::new(&mut s.drive_refresh_s, 3..=120).suffix(" s"));
        ui.end_row();

        lab(ui, "Threads actifs", "");
        ui.label(RichText::new(format!("{}", rayon::current_num_threads())).color(f.pal.accent2));
        ui.end_row();
    });
}

fn files(ui: &mut Ui, s: &mut Settings) {
    section(ui, "Affichage");
    grid(ui, "set_files", |ui| {
        lab(ui, "Fichiers cachés", "Afficher les éléments masqués");
        ui.checkbox(&mut s.show_hidden, "");
        ui.end_row();

        lab(ui, "Barre latérale", "");
        ui.checkbox(&mut s.show_sidebar, "");
        ui.end_row();

        lab(ui, "Icônes", "Pictogramme devant chaque nom");
        ui.checkbox(&mut s.show_icons, "");
        ui.end_row();

        lab(ui, "Colonnes", "Le nom est toujours affiché");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.col_modified, "Date");
            ui.checkbox(&mut s.col_kind, "Type");
            ui.checkbox(&mut s.col_size, "Taille");
        });
        ui.end_row();

        lab(ui, "Format de date", "");
        seg(ui, &mut s.date_format);
        ui.end_row();
    });

    section(ui, "Sécurité");
    grid(ui, "set_safe", |ui| {
        lab(ui, "Confirmer les suppressions", "La suppression est définitive (pas encore de corbeille)");
        ui.checkbox(&mut s.confirm_delete, "");
        ui.end_row();
    });
}

fn editor(ui: &mut Ui, s: &mut Settings) {
    section(ui, "Éditeur rapide");
    grid(ui, "set_editor", |ui| {
        lab(ui, "Numéros de ligne", "");
        ui.checkbox(&mut s.editor_numbers, "");
        ui.end_row();

        lab(ui, "Taille max. éditable", "Au-delà : lecture seule des premiers Mo");
        ui.add(egui::Slider::new(&mut s.max_edit_mb, 1..=64).suffix(" Mo"));
        ui.end_row();

        lab(ui, "Aperçu hexadécimal", "Octets lus pour un fichier binaire");
        ui.add(egui::Slider::new(&mut s.hex_kb, 4..=1024).suffix(" Ko"));
        ui.end_row();

        lab(ui, "Taille max. d'une image", "");
        ui.add(egui::Slider::new(&mut s.image_max_mb, 4..=512).suffix(" Mo"));
        ui.end_row();

        lab(ui, "Dimension max. d'une image", "Réduite à cette taille avant affichage");
        ui.add(egui::Slider::new(&mut s.max_image_dim, 512..=8192).step_by(256.0).suffix(" px"));
        ui.end_row();

        lab(ui, "Délai avant chargement", "Évite de lire pendant un défilement rapide");
        ui.add(egui::Slider::new(&mut s.debounce_ms, 0..=400).suffix(" ms"));
        ui.end_row();
    });
}

fn about(ui: &mut Ui, st: &mut State, s: &mut Settings, logo: Option<&TextureHandle>, actions: &mut Vec<Action>) {
    let f = theme::fx();
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if let Some(t) = logo {
            ui.add(egui::Image::from_texture(t).fit_to_exact_size(vec2(64.0, 64.0)));
        }
        ui.vertical(|ui| {
            fx::gradient_text(ui, "Skript Drive", 24.0);
            ui.label(RichText::new(format!("Version {}", changelog::VERSION)).color(f.pal.muted));
            ui.label(RichText::new("Explorateur de fichiers Windows ultra-rapide, 100 % Rust").small().color(f.pal.muted));
        });
    });

    section(ui, "Outils");
    ui.horizontal_wrapped(|ui| {
        if fx::button(ui, "✨ Voir les nouveautés").clicked() {
            actions.push(Action::OpenChangelog);
        }
        if fx::button(ui, "📂 Dossier des paramètres").clicked() {
            actions.push(Action::OpenConfigDir);
        }
    });

    section(ui, "Réinitialisation");
    ui.horizontal(|ui| {
        if st.confirm_reset {
            ui.label(RichText::new("Tout remettre par défaut ?").color(f.pal.warn));
            if fx::button(ui, "Oui, réinitialiser").clicked() {
                let keep = s.last_seen_version.clone();
                *s = Settings::default();
                s.last_seen_version = keep;
                st.scale_edit = s.ui_scale;
                st.confirm_reset = false;
            }
            if fx::button(ui, "Annuler").clicked() {
                st.confirm_reset = false;
            }
        } else if fx::button(ui, "↺ Réinitialiser tous les paramètres").clicked() {
            st.confirm_reset = true;
        }
    });

    ui.add_space(14.0);
    ui.label(RichText::new("© Skript Apps — licence MIT").small().color(f.pal.faint));
}
