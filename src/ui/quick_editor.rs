//! Éditeur / visualisateur rapide (panneau latéral) : texte éditable avec numéros de ligne,
//! image redimensionnée, aperçu hexadécimal. Le chargement est asynchrone (voir editor::loader).

use std::path::{Path, PathBuf};

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, Color32, RichText, TextStyle, TextWrapMode, TextureHandle, TextureOptions};

use crate::core::fs_reader::human_size;
use crate::editor::loader::{self, Document, Loader};
use crate::theme;
use crate::ui::fx::{self, Dialog};

struct TextDoc {
    text: String,
    crlf: bool,
    read_only: bool,
    dirty: bool,
    rev: u64,
    lines: usize,
    numbers: String,
    size: u64,
    note: Option<String>,
}

struct ImageDoc {
    tex: TextureHandle,
    w: u32,
    h: u32,
    size: u64,
}

struct BinDoc {
    lines: Vec<String>,
    size: u64,
    kind: String,
    truncated: bool,
}

enum Content {
    Empty,
    Error(String),
    Text(TextDoc),
    Image(ImageDoc),
    Binary(BinDoc),
}

#[derive(Clone)]
enum Prompt {
    Switch(PathBuf),
    Close,
}

struct SaveDone {
    path: PathBuf,
    rev: u64,
    result: Result<(), String>,
}

pub struct QuickEditor {
    pub open: bool,
    loader: Loader,
    save_tx: Sender<SaveDone>,
    save_rx: Receiver<SaveDone>,
    path: Option<PathBuf>,
    loading: bool,
    content: Content,
    prompt: Dialog<Prompt>,
    after_save: Option<Prompt>,
    message: Option<String>,
}

fn count_lines(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'\n').count() + 1
}

fn numbers(n: usize) -> String {
    let mut out = String::with_capacity(n * 6);
    for i in 1..=n {
        if i > 1 {
            out.push('\n');
        }
        out.push_str(&i.to_string());
    }
    out
}

impl QuickEditor {
    pub fn new() -> Self {
        let (save_tx, save_rx) = unbounded();
        Self {
            open: false,
            loader: Loader::new(),
            save_tx,
            save_rx,
            path: None,
            loading: false,
            content: Content::Empty,
            prompt: Dialog::new(),
            after_save: None,
            message: None,
        }
    }

    pub fn current(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn dirty(&self) -> bool {
        matches!(&self.content, Content::Text(d) if d.dirty)
    }

    fn start_load(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.loading = true;
        self.message = None;
        let c = ctx.clone();
        self.loader.request(path, move || c.request_repaint());
    }

    /// Ouverture explicite (Espace, menu) : demande confirmation si le document est modifié.
    pub fn open_file(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.open = true;
        if self.dirty() && self.path.as_deref() != Some(path.as_path()) {
            self.prompt.open(Prompt::Switch(path));
            return;
        }
        self.start_load(ctx, path);
    }

    /// Suivi de la sélection : ignoré si des modifications sont en cours.
    pub fn follow(&mut self, ctx: &egui::Context, path: PathBuf) {
        if !self.open || self.dirty() || self.prompt.is_open() || self.path.as_deref() == Some(path.as_path()) {
            return;
        }
        self.start_load(ctx, path);
    }

    pub fn request_close(&mut self) {
        if self.dirty() {
            self.prompt.open(Prompt::Close);
        } else {
            self.close();
        }
    }

    fn close(&mut self) {
        self.open = false;
        self.loader.cancel();
        self.loading = false;
        self.content = Content::Empty;
        self.path = None;
        self.prompt.close();
        self.message = None;
    }

    fn proceed(&mut self, ctx: &egui::Context, p: Prompt) {
        match p {
            Prompt::Switch(path) => self.start_load(ctx, path),
            Prompt::Close => self.close(),
        }
    }

    fn save(&mut self, ctx: &egui::Context) {
        let (Some(path), Content::Text(d)) = (&self.path, &self.content) else { return };
        if d.read_only {
            return;
        }
        let (path, text, crlf, rev) = (path.clone(), d.text.clone(), d.crlf, d.rev);
        let tx = self.save_tx.clone();
        let c = ctx.clone();
        rayon::spawn(move || {
            let result = loader::save_text(&path, &text, crlf).map_err(|e| e.to_string());
            let _ = tx.send(SaveDone { path, rev, result });
            c.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Some(l) = self.loader.try_recv() {
            if l.generation != self.loader.latest() {
                continue; // résultat périmé
            }
            self.loading = false;
            self.path = Some(l.path);
            self.content = match l.doc {
                Err(e) => Content::Error(e),
                Ok(Document::Text(t)) => {
                    let lines = count_lines(&t.text);
                    Content::Text(TextDoc {
                        numbers: numbers(lines),
                        lines,
                        text: t.text,
                        crlf: t.crlf,
                        read_only: t.read_only,
                        dirty: false,
                        rev: 0,
                        size: t.size,
                        note: t.note,
                    })
                }
                Ok(Document::Image { color, w, h, size }) => {
                    let tex = ctx.load_texture("skript-preview", color, TextureOptions::LINEAR);
                    Content::Image(ImageDoc { tex, w, h, size })
                }
                Ok(Document::Binary(b)) => {
                    Content::Binary(BinDoc { lines: b.lines, size: b.size, kind: b.kind, truncated: b.truncated })
                }
            };
        }

        while let Ok(done) = self.save_rx.try_recv() {
            if self.path.as_deref() != Some(done.path.as_path()) {
                continue;
            }
            match done.result {
                Ok(()) => {
                    self.message = None;
                    if let Content::Text(d) = &mut self.content {
                        if d.rev == done.rev {
                            d.dirty = false;
                        }
                    }
                    if let Some(p) = self.after_save.take() {
                        self.proceed(ctx, p);
                    }
                }
                Err(e) => {
                    self.message = Some(format!("Échec de l'enregistrement : {e}"));
                    self.after_save = None;
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, numbers: bool) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);

        let mut want_save = false;
        let mut want_close = false;
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            want_save = true;
        }

        let dirty = self.dirty();
        let loading = self.loading;
        let title = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Aperçu rapide".to_string());

        let f = theme::fx();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{title}{}", if dirty { " ●" } else { "" })).strong().size(14.5).color(f.pal.text));
            if loading {
                ui.spinner();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if fx::icon_btn(ui, "✕", "Fermer l'éditeur", true).clicked() {
                    want_close = true;
                }
                if let Content::Text(d) = &mut self.content {
                    if !d.read_only {
                        if fx::glow(ui, None, 1.0, |ui| ui.add_enabled(dirty, egui::Button::new("💾 Enregistrer"))).on_hover_text("Ctrl+S").clicked() {
                            want_save = true;
                        }
                        if fx::glow(ui, None, 1.0, |ui| ui.small_button(if d.crlf { "CRLF" } else { "LF" }))
                            .on_hover_text("Fins de ligne — cliquer pour changer")
                            .clicked()
                        {
                            d.crlf = !d.crlf;
                            d.dirty = true;
                            d.rev += 1;
                        }
                    }
                }
            });
        });

        match &self.content {
            Content::Text(d) => {
                ui.small(format!(
                    "{} lignes · {} · UTF-8 · {}{}",
                    d.lines,
                    human_size(d.size),
                    if d.crlf { "CRLF" } else { "LF" },
                    if d.read_only { " · lecture seule" } else { "" }
                ));
                if let Some(n) = &d.note {
                    ui.small(RichText::new(n.as_str()).color(Color32::from_rgb(250, 204, 21)));
                }
            }
            Content::Image(i) => {
                ui.small(format!("Image {}×{} px · {}", i.w, i.h, human_size(i.size)));
            }
            Content::Binary(b) => {
                ui.small(format!(
                    "Binaire ({}) · {}{}",
                    b.kind,
                    human_size(b.size),
                    if b.truncated { " · aperçu tronqué" } else { "" }
                ));
            }
            _ => {}
        }
        if let Some(m) = &self.message {
            ui.colored_label(f.pal.danger, m.as_str());
        }
        ui.separator();

        match &mut self.content {
            Content::Empty => {
                if loading {
                    ui.centered_and_justified(|ui| ui.spinner());
                } else {
                    ui.centered_and_justified(|ui| ui.weak("Sélectionnez un fichier puis appuyez sur Espace"));
                }
            }
            Content::Error(e) => {
                ui.colored_label(f.pal.danger, e.as_str());
            }
            Content::Text(d) => text_view(ui, d, numbers),
            Content::Image(i) => {
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(egui::Image::from_texture(&i.tex).shrink_to_fit());
                });
            }
            Content::Binary(b) => {
                let row_h = ui.text_style_height(&TextStyle::Monospace);
                egui::ScrollArea::both().auto_shrink([false, false]).show_rows(ui, row_h, b.lines.len(), |ui, range| {
                    for i in range {
                        ui.add(
                            egui::Label::new(RichText::new(b.lines[i].as_str()).monospace())
                                .wrap_mode(TextWrapMode::Extend),
                        );
                    }
                });
            }
        }

        if want_close {
            self.request_close();
        }
        if want_save {
            self.save(&ctx);
        }
        self.show_prompt(&ctx);
    }

    fn show_prompt(&mut self, ctx: &egui::Context) {
        enum Res {
            Save,
            Discard,
            Cancel,
        }
        let vis = self.prompt.visibility(ctx);
        let Some(p) = self.prompt.data().cloned() else { return };
        let active = self.prompt.is_open();
        let mut res = None;
        fx::modal(ctx, "skript_unsaved", vis, None, |ui| {
            ui.label(RichText::new("Modifications non enregistrées").strong().size(15.0));
            ui.add_space(4.0);
            ui.label("Le fichier a été modifié. Que souhaitez-vous faire ?");
            ui.add_space(8.0);
            ui.add_enabled_ui(active, |ui| {
                ui.horizontal(|ui| {
                    if fx::button(ui, "Enregistrer").clicked() {
                        res = Some(Res::Save);
                    }
                    if fx::button(ui, "Abandonner").clicked() {
                        res = Some(Res::Discard);
                    }
                    if fx::button(ui, "Annuler").clicked() {
                        res = Some(Res::Cancel);
                    }
                });
            });
        });
        match res {
            Some(Res::Save) => {
                self.prompt.close();
                self.after_save = Some(p);
                self.save(ctx);
            }
            Some(Res::Discard) => {
                self.prompt.close();
                self.proceed(ctx, p);
            }
            Some(Res::Cancel) => self.prompt.close(),
            None => {}
        }
    }
}

fn text_view(ui: &mut egui::Ui, d: &mut TextDoc, show_numbers: bool) {
    let weak = ui.visuals().weak_text_color();
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            if show_numbers {
                ui.add(egui::Label::new(RichText::new(d.numbers.as_str()).monospace().color(weak)).selectable(false));
            }
            if d.read_only {
                let mut s: &str = &d.text;
                ui.add(
                    egui::TextEdit::multiline(&mut s)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::ZERO)
                        .frame(false),
                );
            } else {
                let r = ui.add(
                    egui::TextEdit::multiline(&mut d.text)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .margin(egui::Margin::ZERO)
                        .frame(false),
                );
                if r.changed() {
                    d.dirty = true;
                    d.rev += 1;
                    let n = count_lines(&d.text);
                    if n != d.lines {
                        d.lines = n;
                        d.numbers = numbers(n);
                    }
                }
            }
        });
    });
}
