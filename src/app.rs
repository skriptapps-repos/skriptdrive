use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui;

use crate::core::drives::{self, Drive};
use crate::core::file_ops;
use crate::core::fs_reader::{self, Entry, Listing, Sort, SortKey};
use crate::ui::context_popup::{self, ContextState};
use crate::ui::quick_editor::QuickEditor;
use crate::ui::{layout, Action};

// ───────────────────────── Modèle ─────────────────────────

pub struct Tab {
    pub id: u64,
    pub path: PathBuf,
    pub history: Vec<PathBuf>,
    pub hist_pos: usize,
    pub entries: Vec<Entry>,
    /// Indices dans `entries` après filtre / fichiers cachés.
    pub view: Vec<usize>,
    pub selected: HashSet<PathBuf>,
    pub anchor: Option<usize>,
    pub sort: Sort,
    pub filter: String,
    pub loading: bool,
    pub error: Option<String>,
    pub req: u64,
    pub addr_edit: Option<String>,
    pub addr_focus: bool,
    pub scroll_to: Option<usize>,
}

impl Tab {
    pub fn new(id: u64, path: PathBuf) -> Self {
        Self {
            id,
            history: vec![path.clone()],
            hist_pos: 0,
            path,
            entries: Vec::new(),
            view: Vec::new(),
            selected: HashSet::new(),
            anchor: None,
            sort: Sort { key: SortKey::Name, ascending: true },
            filter: String::new(),
            loading: false,
            error: None,
            req: 0,
            addr_edit: None,
            addr_focus: false,
            scroll_to: None,
        }
    }

    pub fn title(&self) -> String {
        let t = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string());
        if t.chars().count() > 22 {
            let s: String = t.chars().take(21).collect();
            format!("{s}…")
        } else {
            t
        }
    }

    pub fn rebuild_view(&mut self, show_hidden: bool) {
        let f = self.filter.trim().to_lowercase();
        self.view = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| (show_hidden || !e.hidden) && (f.is_empty() || e.name.to_lowercase().contains(&f)))
            .map(|(i, _)| i)
            .collect();
    }

    /// Chemins sélectionnés, dans l'ordre d'affichage.
    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.view
            .iter()
            .map(|&i| &self.entries[i])
            .filter(|e| self.selected.contains(&e.path))
            .map(|e| e.path.clone())
            .collect()
    }
}

pub struct Pane {
    pub tabs: Vec<Tab>,
    pub active: usize,
}

struct Clip {
    paths: Vec<PathBuf>,
    cut: bool,
}

struct TaskDone {
    label: String,
    error: Option<String>,
}

pub struct SkriptDrive {
    pub panes: Vec<Pane>,
    pub active_pane: usize,
    pub drives: Vec<Drive>,
    pub quick: Vec<(String, PathBuf)>,
    pub favorites: Vec<PathBuf>,
    pub show_hidden: bool,
    pub show_sidebar: bool,
    pub editor: QuickEditor,
    pub status: String,
    pub tasks_running: usize,

    context: Option<ContextState>,
    clip: Option<Clip>,
    confirm_delete: Option<Vec<PathBuf>>,
    rename: Option<(PathBuf, String)>,
    rename_focus: bool,

    next_id: u64,
    next_req: u64,
    list_tx: Sender<Listing>,
    list_rx: Receiver<Listing>,
    drive_tx: Sender<Vec<Drive>>,
    drive_rx: Receiver<Vec<Drive>>,
    task_tx: Sender<TaskDone>,
    task_rx: Receiver<TaskDone>,
    last_drive_refresh: Instant,
}

// ───────────────────────── Utilitaires ─────────────────────────

fn default_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" }))
}

fn quick_access() -> Vec<(String, PathBuf)> {
    let home = default_dir();
    let mut v = vec![("🏠 Dossier personnel".to_string(), home.clone())];
    for (label, sub) in [
        ("📌 Bureau", "Desktop"),
        ("📄 Documents", "Documents"),
        ("📥 Téléchargements", "Downloads"),
        ("📷 Images", "Pictures"),
        ("🎵 Musique", "Music"),
        ("🎬 Vidéos", "Videos"),
    ] {
        let p = home.join(sub);
        if p.is_dir() {
            v.push((label.to_string(), p));
        }
    }
    v
}

fn favorites_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Skript Apps").join("Skript Drive").join("favorites.txt"))
}

fn load_favorites() -> Vec<PathBuf> {
    favorites_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).collect())
        .unwrap_or_default()
}

fn save_favorites(favs: &[PathBuf]) {
    if let Some(f) = favorites_file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text: String = favs.iter().map(|p| format!("{}\n", p.display())).collect();
        let _ = std::fs::write(f, text);
    }
}

fn configure_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.selection.bg_fill = egui::Color32::from_rgb(2, 132, 199); // bleu du logo
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
    });
}

// ───────────────────────── Application ─────────────────────────

impl SkriptDrive {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Option<PathBuf>) -> Self {
        configure_style(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();

        let (list_tx, list_rx) = unbounded();
        let (drive_tx, drive_rx) = unbounded();
        let (task_tx, task_rx) = unbounded();

        let (dir, preview) = match start {
            Some(p) if p.is_dir() => (p, None),
            Some(p) if p.is_file() => (p.parent().map(Path::to_path_buf).unwrap_or_else(default_dir), Some(p)),
            _ => (default_dir(), None),
        };

        let mut app = Self {
            panes: vec![Pane { tabs: vec![Tab::new(1, dir)], active: 0 }],
            active_pane: 0,
            drives: Vec::new(),
            quick: quick_access(),
            favorites: load_favorites(),
            show_hidden: false,
            show_sidebar: true,
            editor: QuickEditor::new(),
            status: String::new(),
            tasks_running: 0,
            context: None,
            clip: None,
            confirm_delete: None,
            rename: None,
            rename_focus: false,
            next_id: 2,
            next_req: 0,
            list_tx,
            list_rx,
            drive_tx,
            drive_rx,
            task_tx,
            task_rx,
            last_drive_refresh: Instant::now(),
        };
        app.load_tab(&ctx, 0, 0);
        app.refresh_drives(&ctx);
        if let Some(p) = preview {
            app.editor.open_file(&ctx, p);
        }
        app
    }

    fn tab_mut(&mut self, pane: usize) -> &mut Tab {
        let p = &mut self.panes[pane];
        &mut p.tabs[p.active]
    }

    pub fn load_tab(&mut self, ctx: &egui::Context, pane: usize, tab: usize) {
        self.next_req += 1;
        let req = self.next_req;
        let t = &mut self.panes[pane].tabs[tab];
        t.req = req;
        t.loading = true;
        t.error = None;
        let path = t.path.clone();
        let tx = self.list_tx.clone();
        let c = ctx.clone();
        fs_reader::spawn_listing(req, path, tx, move || c.request_repaint());
    }

    fn refresh_drives(&mut self, ctx: &egui::Context) {
        self.last_drive_refresh = Instant::now();
        let tx = self.drive_tx.clone();
        let c = ctx.clone();
        rayon::spawn(move || {
            let _ = tx.send(drives::list_drives());
            c.request_repaint();
        });
    }

    fn navigate(&mut self, ctx: &egui::Context, pane: usize, path: PathBuf, push: bool) {
        if pane >= self.panes.len() {
            return;
        }
        self.active_pane = pane;
        let ti = self.panes[pane].active;
        {
            let t = &mut self.panes[pane].tabs[ti];
            if push && t.history.get(t.hist_pos) != Some(&path) {
                t.history.truncate(t.hist_pos + 1);
                t.history.push(path.clone());
                t.hist_pos = t.history.len() - 1;
            }
            t.path = path;
            t.selected.clear();
            t.anchor = None;
            t.filter.clear();
            t.addr_edit = None;
            t.scroll_to = Some(0);
        }
        self.load_tab(ctx, pane, ti);
    }

    fn spawn_task<F>(&mut self, ctx: &egui::Context, label: impl Into<String>, job: F)
    where
        F: FnOnce() -> Result<(), String> + Send + 'static,
    {
        let label = label.into();
        self.tasks_running += 1;
        self.status = format!("{label}…");
        let tx = self.task_tx.clone();
        let c = ctx.clone();
        rayon::spawn(move || {
            let error = job().err();
            let _ = tx.send(TaskDone { label, error });
            c.request_repaint();
        });
    }

    fn paste_job(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, dest: PathBuf, cut: bool) {
        let label = if cut { "Déplacement" } else { "Copie" };
        self.spawn_task(ctx, label, move || {
            for src in &paths {
                let Some(name) = src.file_name() else { continue };
                let mut dst = dest.join(name);
                if dst == *src && cut {
                    continue;
                }
                if dst.exists() {
                    dst = file_ops::unique_dest(&dest, name, true);
                }
                let r = if cut { file_ops::move_path(src, &dst) } else { file_ops::copy_recursive(src, &dst) };
                r.map_err(|e| format!("{} : {e}", src.display()))?;
            }
            Ok(())
        });
    }

    // ── Réception des résultats d'arrière-plan ──

    fn poll(&mut self, ctx: &egui::Context) {
        let sh = self.show_hidden;
        while let Ok(l) = self.list_rx.try_recv() {
            'outer: for pane in &mut self.panes {
                for t in &mut pane.tabs {
                    if t.req != l.req {
                        continue;
                    }
                    t.loading = false;
                    match l.result {
                        Ok(mut v) => {
                            fs_reader::sort_entries(&mut v, t.sort);
                            t.entries = v;
                            t.error = None;
                            if !t.selected.is_empty() {
                                let keep: HashSet<&PathBuf> = t.entries.iter().map(|e| &e.path).collect();
                                let kept: HashSet<PathBuf> = t.selected.iter().filter(|p| keep.contains(p)).cloned().collect();
                                t.selected = kept;
                            }
                            t.rebuild_view(sh);
                        }
                        Err(e) => {
                            t.error = Some(e);
                            t.entries.clear();
                            t.view.clear();
                        }
                    }
                    break 'outer;
                }
            }
        }

        while let Ok(d) = self.drive_rx.try_recv() {
            self.drives = d;
        }

        let mut refresh = false;
        while let Ok(done) = self.task_rx.try_recv() {
            self.tasks_running = self.tasks_running.saturating_sub(1);
            match done.error {
                Some(e) => self.status = format!("{} : échec — {e}", done.label),
                None => self.status = format!("{} terminé", done.label),
            }
            refresh = true;
        }
        if refresh {
            for p in 0..self.panes.len() {
                let ti = self.panes[p].active;
                self.load_tab(ctx, p, ti);
            }
        }

        if self.last_drive_refresh.elapsed() > Duration::from_secs(15) {
            self.refresh_drives(ctx);
        }
        ctx.request_repaint_after(Duration::from_secs(15));
    }

    fn handle_dropped(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if dropped.is_empty() {
            return;
        }
        let dest = self.tab_mut(self.active_pane).path.clone();
        self.paste_job(ctx, dropped, dest, false);
    }

    // ── Raccourcis clavier ──

    fn handle_shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        use egui::{Event, Key, Modifiers as M};
        if ctx.wants_keyboard_input() || self.confirm_delete.is_some() || self.rename.is_some() {
            return;
        }
        // Rien à faire sans événement clavier (évite tout calcul à chaque frame).
        let any = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, Event::Key { pressed: true, .. } | Event::Copy | Event::Cut | Event::Paste(_))
            })
        });
        if !any {
            return;
        }

        let ap = self.active_pane;
        let pressed = |m: M, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        // egui-winit transforme Ctrl+C / Ctrl+X / Ctrl+V (même avec Maj) en événements
        // Copy / Cut / Paste au lieu d'événements Key.
        let (ev_copy, ev_cut, ev_paste, shift) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, Event::Copy)),
                i.events.iter().any(|e| matches!(e, Event::Cut)),
                i.events.iter().any(|e| matches!(e, Event::Paste(_))),
                i.modifiers.shift,
            )
        });

        if pressed(M::COMMAND | M::SHIFT, Key::N) {
            let dir = self.tab_mut(ap).path.clone();
            actions.push(Action::NewFolder(dir));
        }
        if pressed(M::ALT, Key::ArrowLeft) || pressed(M::NONE, Key::Backspace) {
            actions.push(Action::Back(ap));
        }
        if pressed(M::ALT, Key::ArrowRight) {
            actions.push(Action::Forward(ap));
        }
        if pressed(M::ALT, Key::ArrowUp) {
            actions.push(Action::Up(ap));
        }
        if pressed(M::NONE, Key::F5) {
            actions.push(Action::Refresh(ap));
        }
        if pressed(M::COMMAND, Key::T) {
            actions.push(Action::NewTab(ap, None));
        }
        if pressed(M::COMMAND, Key::W) {
            let (n, i) = (self.panes[ap].tabs.len(), self.panes[ap].active);
            if n > 1 {
                actions.push(Action::CloseTab(ap, i));
            }
        }
        if pressed(M::COMMAND, Key::L) || pressed(M::NONE, Key::F4) {
            let t = self.tab_mut(ap);
            t.addr_edit = Some(t.path.display().to_string());
            t.addr_focus = true;
        }
        if pressed(M::COMMAND, Key::A) {
            let t = self.tab_mut(ap);
            let all: Vec<PathBuf> = t.view.iter().map(|&i| t.entries[i].path.clone()).collect();
            t.selected = all.into_iter().collect();
        }
        if pressed(M::NONE, Key::ArrowDown) {
            self.move_selection(ctx, 1);
        }
        if pressed(M::NONE, Key::ArrowUp) {
            self.move_selection(ctx, -1);
        }

        let enter = pressed(M::NONE, Key::Enter);
        let space = pressed(M::NONE, Key::Space);
        let f2 = pressed(M::NONE, Key::F2);
        let del = pressed(M::NONE, Key::Delete);
        if enter || space || f2 || del || ev_copy || ev_cut {
            let sel = self.tab_mut(ap).selected_paths();
            if let Some(p) = sel.first() {
                if enter {
                    actions.push(if p.is_dir() { Action::Navigate(ap, p.clone()) } else { Action::Open(p.clone()) });
                }
                if space {
                    actions.push(Action::Preview(p.clone()));
                }
                if f2 && sel.len() == 1 {
                    actions.push(Action::Rename(p.clone()));
                }
                if ev_copy && shift {
                    actions.push(Action::CopyPath(p.display().to_string()));
                } else if ev_copy {
                    actions.push(Action::Copy(sel.clone()));
                }
                if ev_cut {
                    actions.push(Action::Cut(sel.clone()));
                }
            }
            if del && !sel.is_empty() {
                actions.push(Action::Delete(sel));
            }
        }
        if ev_paste {
            let dest = self.tab_mut(ap).path.clone();
            actions.push(Action::Paste(dest));
        }
    }

    fn move_selection(&mut self, ctx: &egui::Context, delta: isize) {
        let ap = self.active_pane;
        let t = self.tab_mut(ap);
        if t.view.is_empty() {
            return;
        }
        let cur = t.anchor.map(|a| a as isize).unwrap_or(-1);
        let ni = (cur + delta).clamp(0, t.view.len() as isize - 1) as usize;
        let (path, is_dir) = {
            let e = &t.entries[t.view[ni]];
            (e.path.clone(), e.is_dir)
        };
        t.selected.clear();
        t.selected.insert(path.clone());
        t.anchor = Some(ni);
        t.scroll_to = Some(ni);
        if !is_dir {
            self.editor.follow(ctx, path); // aperçu en direct si le panneau est ouvert (debounce côté loader)
        }
    }

    // ── Exécution des actions ──

    fn apply(&mut self, ctx: &egui::Context, a: Action) {
        match a {
            Action::FocusPane(i) => {
                if i < self.panes.len() {
                    self.active_pane = i;
                }
            }
            Action::Navigate(p, path) => self.navigate(ctx, p, path, true),
            Action::Back(p) => {
                let t = self.tab_mut(p);
                if t.hist_pos > 0 {
                    t.hist_pos -= 1;
                    let path = t.history[t.hist_pos].clone();
                    self.navigate(ctx, p, path, false);
                }
            }
            Action::Forward(p) => {
                let t = self.tab_mut(p);
                if t.hist_pos + 1 < t.history.len() {
                    t.hist_pos += 1;
                    let path = t.history[t.hist_pos].clone();
                    self.navigate(ctx, p, path, false);
                }
            }
            Action::Up(p) => {
                let parent = self.tab_mut(p).path.parent().map(Path::to_path_buf);
                if let Some(par) = parent {
                    self.navigate(ctx, p, par, true);
                }
            }
            Action::Refresh(p) => {
                let ti = self.panes[p].active;
                self.load_tab(ctx, p, ti);
            }
            Action::NewTab(p, path) => {
                let id = self.next_id;
                self.next_id += 1;
                let path = path.unwrap_or_else(|| self.panes[p].tabs[self.panes[p].active].path.clone());
                let pane = &mut self.panes[p];
                pane.tabs.push(Tab::new(id, path));
                pane.active = pane.tabs.len() - 1;
                self.active_pane = p;
                let ti = pane.active;
                self.load_tab(ctx, p, ti);
            }
            Action::CloseTab(p, i) => {
                let pane = &mut self.panes[p];
                if pane.tabs.len() > 1 && i < pane.tabs.len() {
                    pane.tabs.remove(i);
                    if pane.active >= pane.tabs.len() {
                        pane.active = pane.tabs.len() - 1;
                    } else if pane.active > i {
                        pane.active -= 1;
                    }
                }
            }
            Action::SwitchTab(p, i) => {
                if i < self.panes[p].tabs.len() {
                    self.panes[p].active = i;
                    self.active_pane = p;
                }
            }
            Action::Sort(p, key) => {
                let sh = self.show_hidden;
                let t = self.tab_mut(p);
                if t.sort.key == key {
                    t.sort.ascending = !t.sort.ascending;
                } else {
                    t.sort = Sort { key, ascending: true };
                }
                let s = t.sort;
                fs_reader::sort_entries(&mut t.entries, s);
                t.rebuild_view(sh);
            }
            Action::Open(path) => {
                if let Err(e) = file_ops::open_default(&path) {
                    self.status = format!("Impossible d'ouvrir : {e}");
                }
            }
            Action::Preview(path) => {
                if path.is_dir() {
                    return;
                }
                if self.editor.open && self.editor.current() == Some(path.as_path()) {
                    self.editor.request_close();
                } else {
                    self.editor.open_file(ctx, path);
                }
            }
            Action::Follow(path) => {
                if self.editor.open {
                    self.editor.follow(ctx, path);
                }
            }
            Action::ShowContext { pane, target, pos } => {
                self.active_pane = pane;
                let t = self.tab_mut(pane);
                let mut is_dir = false;
                if let Some(p) = &target {
                    if !t.selected.contains(p) {
                        t.selected.clear();
                        t.selected.insert(p.clone());
                    }
                    is_dir = t.entries.iter().find(|e| &e.path == p).map(|e| e.is_dir).unwrap_or(false);
                } else {
                    t.selected.clear();
                }
                let paths = if target.is_some() { t.selected_paths() } else { Vec::new() };
                let dir = t.path.clone();
                self.context = Some(ContextState { pos, pane, target, target_is_dir: is_dir, paths, dir });
            }
            Action::Terminal(dir) => {
                if let Err(e) = file_ops::open_terminal(&dir) {
                    self.status = format!("Terminal : {e}");
                }
            }
            Action::CopyPath(s) => {
                ctx.copy_text(s);
                self.status = "Chemin copié".into();
            }
            Action::Reveal(p) => {
                let _ = file_ops::reveal(&p);
            }
            Action::Copy(paths) => {
                self.status = format!("{} élément(s) copié(s)", paths.len());
                self.clip = Some(Clip { paths, cut: false });
            }
            Action::Cut(paths) => {
                self.status = format!("{} élément(s) coupé(s)", paths.len());
                self.clip = Some(Clip { paths, cut: true });
            }
            Action::Paste(dest) => {
                if let Some(c) = self.clip.take() {
                    let cut = c.cut;
                    if !cut {
                        self.clip = Some(Clip { paths: c.paths.clone(), cut: false });
                    }
                    self.paste_job(ctx, c.paths, dest, cut);
                }
            }
            Action::Rename(path) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.rename = Some((path, name));
                self.rename_focus = true;
            }
            Action::Delete(paths) => self.confirm_delete = Some(paths),
            Action::NewFolder(dir) => {
                self.spawn_task(ctx, "Nouveau dossier", move || {
                    file_ops::new_folder(&dir).map(|_| ()).map_err(|e| e.to_string())
                });
            }
            Action::NativeMenu(paths) => {
                // Le vrai IContextMenu (7-Zip, Git…) arrive avec win32/context_menu.rs.
                if let Some(p) = paths.first() {
                    let _ = file_ops::reveal(p);
                }
                self.status = "Menu Windows natif : à venir (win32/context_menu.rs) — Explorateur ouvert en attendant".into();
            }
            Action::AddFavorite(p) => {
                if !self.favorites.contains(&p) {
                    self.favorites.push(p);
                    save_favorites(&self.favorites);
                }
            }
            Action::RemoveFavorite(p) => {
                self.favorites.retain(|f| f != &p);
                save_favorites(&self.favorites);
            }
            Action::ToggleSplit => {
                if self.panes.len() == 1 {
                    let id = self.next_id;
                    self.next_id += 1;
                    let path = self.panes[0].tabs[self.panes[0].active].path.clone();
                    self.panes.push(Pane { tabs: vec![Tab::new(id, path)], active: 0 });
                    self.load_tab(ctx, 1, 0);
                } else {
                    self.panes.truncate(1);
                    self.active_pane = 0;
                }
            }
            Action::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                let sh = self.show_hidden;
                for pane in &mut self.panes {
                    for t in &mut pane.tabs {
                        t.rebuild_view(sh);
                    }
                }
            }
            Action::ToggleEditor => {
                if self.editor.open {
                    self.editor.request_close();
                } else {
                    self.editor.open = true;
                    let ap = self.active_pane;
                    let first = self.tab_mut(ap).selected_paths().into_iter().find(|p| p.is_file());
                    if let Some(p) = first {
                        self.editor.open_file(ctx, p);
                    }
                }
            }
        }
    }

    // ── Dialogues ──

    fn show_dialogs(&mut self, ctx: &egui::Context) {
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        if let Some(paths) = self.confirm_delete.clone() {
            let mut decision: Option<bool> = None;
            egui::Window::new("Supprimer définitivement ?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    if paths.len() == 1 {
                        let n = paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        ui.label(format!("« {n} » sera supprimé définitivement."));
                    } else {
                        ui.label(format!("{} éléments seront supprimés définitivement.", paths.len()));
                    }
                    ui.weak("Irréversible (la corbeille arrive avec win32/).");
                    ui.horizontal(|ui| {
                        if ui.button("Supprimer").clicked() {
                            decision = Some(true);
                        }
                        if ui.button("Annuler").clicked() {
                            decision = Some(false);
                        }
                    });
                });
            if esc {
                decision = Some(false);
            }
            match decision {
                Some(true) => {
                    self.confirm_delete = None;
                    self.spawn_task(ctx, "Suppression", move || {
                        for p in &paths {
                            file_ops::delete_permanent(p).map_err(|e| format!("{} : {e}", p.display()))?;
                        }
                        Ok(())
                    });
                }
                Some(false) => self.confirm_delete = None,
                None => {}
            }
        }

        if let Some((path, mut name)) = self.rename.clone() {
            let mut decision: Option<bool> = None;
            let focus = self.rename_focus;
            egui::Window::new("Renommer")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(320.0));
                    if focus {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        decision = Some(true);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Renommer").clicked() {
                            decision = Some(true);
                        }
                        if ui.button("Annuler").clicked() {
                            decision = Some(false);
                        }
                    });
                });
            self.rename_focus = false;
            if esc {
                decision = Some(false);
            }
            match decision {
                Some(true) => {
                    self.rename = None;
                    let new = name.trim().to_owned();
                    self.spawn_task(ctx, "Renommage", move || {
                        file_ops::rename(&path, &new).map(|_| ()).map_err(|e| e.to_string())
                    });
                }
                Some(false) => self.rename = None,
                None => self.rename = Some((path, name)),
            }
        }
    }
}

impl eframe::App for SkriptDrive {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        self.handle_dropped(ctx);

        let mut actions: Vec<Action> = Vec::new();
        self.handle_shortcuts(ctx, &mut actions);
        layout::show(self, ctx, &mut actions);

        let closed = if let Some(st) = &self.context {
            context_popup::show(ctx, st, self.clip.is_some(), &mut actions)
        } else {
            false
        };
        if closed {
            self.context = None;
        }

        self.show_dialogs(ctx);

        for a in actions {
            self.apply(ctx, a);
        }
    }
}
