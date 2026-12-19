//! Lecture ultra-rapide d'un dossier.
//! Windows : FindFirstFileExW + FIND_FIRST_EX_LARGE_FETCH + FindExInfoBasic
//! (pas de noms courts 8.3, gros tampons) ; ailleurs : repli sur std::fs.
//! Le thread UI ne fait jamais d'I/O : `spawn_listing` travaille sur le pool rayon.

use std::cmp::Ordering;
use std::io;
use std::path::{Path, PathBuf};

use crossbeam_channel::Sender;
use rayon::slice::ParallelSliceMut;

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub hidden: bool,
    pub size: u64,
    /// Secondes depuis l'epoch Unix (0 = inconnu).
    pub modified: i64,
}

impl Entry {
    /// Extension en minuscules (vide pour un dossier).
    pub fn ext(&self) -> String {
        if self.is_dir {
            return String::new();
        }
        Path::new(&self.name)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Modified,
    Kind,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub key: SortKey,
    pub ascending: bool,
}

/// Résultat d'une lecture asynchrone.
pub struct Listing {
    pub req: u64,
    pub path: PathBuf,
    pub result: Result<Vec<Entry>, String>,
}

pub fn spawn_listing(req: u64, path: PathBuf, tx: Sender<Listing>, wake: impl Fn() + Send + 'static) {
    rayon::spawn(move || {
        let result = read_dir(&path).map_err(|e| e.to_string());
        let _ = tx.send(Listing { req, path, result });
        wake();
    });
}

// ───────────────────────── Tri ─────────────────────────

fn take_digits(it: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut s = String::new();
    while let Some(&c) = it.peek() {
        if c.is_ascii_digit() {
            s.push(c);
            it.next();
        } else {
            break;
        }
    }
    s
}

/// Tri « naturel » insensible à la casse (file2 < file10), comme l'Explorateur.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if x.is_ascii_digit() && y.is_ascii_digit() {
                    let na = take_digits(&mut ai);
                    let nb = take_digits(&mut bi);
                    let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                    let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                    if o != Ordering::Equal {
                        return o;
                    }
                } else {
                    ai.next();
                    bi.next();
                    let o = x.to_lowercase().cmp(y.to_lowercase());
                    if o != Ordering::Equal {
                        return o;
                    }
                }
            }
        }
    }
}

/// Dossiers toujours en premier, puis tri demandé (parallèle via rayon).
pub fn sort_entries(v: &mut [Entry], s: Sort) {
    v.par_sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| {
            let o = match s.key {
                SortKey::Name => natural_cmp(&a.name, &b.name),
                SortKey::Modified => a.modified.cmp(&b.modified).then_with(|| natural_cmp(&a.name, &b.name)),
                SortKey::Size => a.size.cmp(&b.size).then_with(|| natural_cmp(&a.name, &b.name)),
                SortKey::Kind => a.ext().cmp(&b.ext()).then_with(|| natural_cmp(&a.name, &b.name)),
            };
            if s.ascending {
                o
            } else {
                o.reverse()
            }
        })
    });
}

pub fn human_size(b: u64) -> String {
    const U: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} o")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

// ───────────────────────── Lecture (Windows) ─────────────────────────

#[cfg(windows)]
fn win_err(e: windows::core::Error) -> io::Error {
    // HRESULT_FROM_WIN32 → code Win32
    io::Error::from_raw_os_error((e.code().0 as u32 & 0xFFFF) as i32)
}

#[cfg(windows)]
fn filetime_to_unix(high: u32, low: u32) -> i64 {
    let t = ((high as u64) << 32) | low as u64;
    if t == 0 {
        0
    } else {
        (t / 10_000_000) as i64 - 11_644_473_600
    }
}

#[cfg(windows)]
pub fn read_dir(dir: &Path) -> io::Result<Vec<Entry>> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FIND_FIRST_EX_LARGE_FETCH, WIN32_FIND_DATAW,
    };

    let mut pattern: Vec<u16> = dir.as_os_str().encode_wide().collect();
    if !matches!(pattern.last(), Some(&c) if c == b'\\' as u16 || c == b'/' as u16) {
        pattern.push(b'\\' as u16);
    }
    pattern.push(b'*' as u16);
    pattern.push(0);

    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe {
        FindFirstFileExW(
            PCWSTR(pattern.as_ptr()),
            FindExInfoBasic,
            &mut data as *mut WIN32_FIND_DATAW as *mut c_void,
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        )
    }
    .map_err(win_err)?;

    let mut out = Vec::with_capacity(512);
    loop {
        let len = data.cFileName.iter().position(|&c| c == 0).unwrap_or(data.cFileName.len());
        let name = String::from_utf16_lossy(&data.cFileName[..len]);
        if name != "." && name != ".." {
            let attrs = data.dwFileAttributes;
            let path = dir.join(&name);
            out.push(Entry {
                is_dir: attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0,
                hidden: attrs & FILE_ATTRIBUTE_HIDDEN.0 != 0,
                size: ((data.nFileSizeHigh as u64) << 32) | data.nFileSizeLow as u64,
                modified: filetime_to_unix(data.ftLastWriteTime.dwHighDateTime, data.ftLastWriteTime.dwLowDateTime),
                path,
                name,
            });
        }
        if unsafe { FindNextFileW(handle, &mut data) }.is_err() {
            break; // ERROR_NO_MORE_FILES (ou erreur en cours de lecture : on garde ce qu'on a)
        }
    }
    unsafe {
        let _ = FindClose(handle);
    }
    Ok(out)
}

// ───────────────────────── Lecture (repli non-Windows, pour le dev) ─────────────────────────

#[cfg(not(windows))]
pub fn read_dir(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let Ok(e) = e else { continue };
        let Ok(meta) = e.metadata() else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        out.push(Entry {
            hidden: name.starts_with('.'),
            is_dir: meta.is_dir(),
            size: meta.len(),
            modified,
            path: e.path(),
            name,
        });
    }
    Ok(out)
}
