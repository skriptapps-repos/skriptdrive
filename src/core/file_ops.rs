//! Opérations fichiers de base. Toutes sont appelées depuis un thread de fond
//! (voir `SkriptDrive::spawn_task`). La corbeille (IFileOperation) et la progression
//! fine arrivent avec win32/ et ui/task_manager.rs.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Nom libre dans `dir` : « x - Copie.ext », « x - Copie (2).ext »… (copy) ou « x (2) » (sinon).
pub fn unique_dest(dir: &Path, name: &OsStr, copy: bool) -> PathBuf {
    let base = dir.join(name);
    if !base.exists() {
        return base;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 1u32.. {
        let cand = if copy {
            if n == 1 {
                format!("{stem} - Copie{ext}")
            } else {
                format!("{stem} - Copie ({n}){ext}")
            }
        } else {
            format!("{stem} ({}){ext}", n + 1)
        };
        let path = dir.join(cand);
        if !path.exists() {
            return path;
        }
    }
    base
}

pub fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    if dst.starts_with(src) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "impossible de copier un dossier dans lui-même"));
    }
    if !src.is_dir() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        return Ok(());
    }
    for entry in walkdir::WalkDir::new(src) {
        let entry = entry.map_err(io::Error::from)?;
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Autre volume : copie puis suppression.
    copy_recursive(src, dst)?;
    delete_permanent(src)
}

pub fn delete_permanent(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        fs::remove_file(path).or_else(|_| fs::remove_dir(path))
    } else if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

pub fn rename(path: &Path, new_name: &str) -> io::Result<PathBuf> {
    let new_name = new_name.trim();
    if new_name.is_empty() || new_name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "nom invalide"));
    }
    let dst = path.with_file_name(new_name);
    fs::rename(path, &dst)?;
    Ok(dst)
}

pub fn new_folder(dir: &Path) -> io::Result<PathBuf> {
    let p = unique_dest(dir, OsStr::new("Nouveau dossier"), false);
    fs::create_dir(&p)?;
    Ok(p)
}

// ───────────── Lancement de programmes ─────────────

#[cfg(windows)]
pub fn open_default(path: &Path) -> io::Result<()> {
    Command::new("explorer.exe").arg(path).spawn().map(|_| ())
}
#[cfg(not(windows))]
pub fn open_default(path: &Path) -> io::Result<()> {
    Command::new("xdg-open").arg(path).spawn().map(|_| ())
}

#[cfg(windows)]
pub fn open_terminal(dir: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Windows Terminal si présent (le répertoire courant évite tout souci de guillemets)…
    if Command::new("wt.exe").args(["-d", "."]).current_dir(dir).spawn().is_ok() {
        return Ok(());
    }
    // …sinon une console cmd classique.
    Command::new("cmd.exe")
        .args(["/C", "start", "Terminal", "cmd.exe"])
        .current_dir(dir)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
}
#[cfg(not(windows))]
pub fn open_terminal(dir: &Path) -> io::Result<()> {
    Command::new("x-terminal-emulator").current_dir(dir).spawn().map(|_| ())
}

#[cfg(windows)]
pub fn reveal(path: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn().map(|_| ())
}
#[cfg(not(windows))]
pub fn reveal(path: &Path) -> io::Result<()> {
    Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn().map(|_| ())
}
