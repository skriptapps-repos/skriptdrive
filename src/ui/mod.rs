use std::path::PathBuf;

use eframe::egui::Pos2;

use crate::core::fs_reader::SortKey;

pub mod changelog_ui;
pub mod context_popup;
pub mod file_list;
pub mod fx;
pub mod layout;
pub mod quick_editor;
pub mod settings_ui;
// À venir : address_bar, task_manager, command_palette, keybindings

/// Intentions émises par l'UI pendant le rendu ; `SkriptDrive::apply` les exécute ensuite
/// (évite tout conflit d'emprunts pendant le dessin).
pub enum Action {
    FocusPane(usize),
    Navigate(usize, PathBuf),
    Back(usize),
    Forward(usize),
    Up(usize),
    Refresh(usize),
    NewTab(usize, Option<PathBuf>),
    CloseTab(usize, usize),
    SwitchTab(usize, usize),
    Sort(usize, SortKey),
    Open(PathBuf),
    /// Espace : ouvre/ferme l'aperçu-édition rapide.
    Preview(PathBuf),
    /// Sélection d'un fichier : met à jour l'aperçu s'il est déjà ouvert.
    Follow(PathBuf),
    ShowContext { pane: usize, target: Option<PathBuf>, pos: Pos2 },
    Terminal(PathBuf),
    CopyPath(String),
    Reveal(PathBuf),
    Copy(Vec<PathBuf>),
    Cut(Vec<PathBuf>),
    Paste(PathBuf),
    Rename(PathBuf),
    Delete(Vec<PathBuf>),
    NewFolder(PathBuf),
    NativeMenu(Vec<PathBuf>),
    AddFavorite(PathBuf),
    RemoveFavorite(PathBuf),
    ToggleSplit,
    ToggleHidden,
    ToggleSidebar,
    ToggleEditor,
    OpenSettings,
    OpenChangelog,
    /// Ouvre le dossier des paramètres dans l'Explorateur.
    OpenConfigDir,
    /// Relance l'application (réglages « au prochain lancement »).
    Restart,
}
