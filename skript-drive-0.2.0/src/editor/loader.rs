//! Chargement asynchrone pour l'éditeur/visualisateur rapide.
//!
//! * Détection du type : image / texte-code / binaire (infer + sniff UTF-8).
//! * Annulation : compteur `AtomicU64` ; chaque `request` invalide les précédentes.
//! * Debounce : le thread attend `DEBOUNCE` avant toute I/O ; si l'utilisateur a changé
//!   de fichier entre-temps, il s'arrête sans rien lire.
//! * Sauvegarde atomique : écriture dans un fichier temporaire + renommage.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::ColorImage;

// Limites réglables à chaud depuis les paramètres (voir `apply_limits`).
static DEBOUNCE_MS: AtomicU64 = AtomicU64::new(70);
/// Au-delà : lecture seule des premiers Mo (le visualisateur ropey viendra ensuite).
static MAX_EDIT: AtomicU64 = AtomicU64::new(2 * 1024 * 1024);
static MAX_IMAGE: AtomicU64 = AtomicU64::new(64 * 1024 * 1024);
static MAX_DIM: AtomicU32 = AtomicU32::new(2048);
static HEX: AtomicU64 = AtomicU64::new(64 * 1024);

pub fn apply_limits(edit_mb: u32, image_mb: u32, image_dim: u32, hex_kb: u32, debounce_ms: u32) {
    MAX_EDIT.store(edit_mb as u64 * 1024 * 1024, Ordering::Relaxed);
    MAX_IMAGE.store(image_mb as u64 * 1024 * 1024, Ordering::Relaxed);
    MAX_DIM.store(image_dim, Ordering::Relaxed);
    HEX.store(hex_kb as u64 * 1024, Ordering::Relaxed);
    DEBOUNCE_MS.store(debounce_ms as u64, Ordering::Relaxed);
}

pub struct TextData {
    pub text: String, // fins de ligne normalisées en \n
    pub crlf: bool,
    pub read_only: bool,
    pub size: u64,
    pub note: Option<String>,
}

pub struct BinData {
    pub lines: Vec<String>,
    pub size: u64,
    pub kind: String,
    pub truncated: bool,
}

pub enum Document {
    Text(TextData),
    Image { color: ColorImage, w: u32, h: u32, size: u64 },
    Binary(BinData),
}

pub struct Loaded {
    pub generation: u64,
    pub path: PathBuf,
    pub doc: Result<Document, String>,
}

pub struct Loader {
    gen: Arc<AtomicU64>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
}

impl Loader {
    pub fn new() -> Self {
        let (tx, rx) = unbounded();
        Self { gen: Arc::new(AtomicU64::new(0)), tx, rx }
    }

    pub fn latest(&self) -> u64 {
        self.gen.load(Ordering::SeqCst)
    }

    /// Invalide tout chargement en cours.
    pub fn cancel(&self) {
        self.gen.fetch_add(1, Ordering::SeqCst);
    }

    pub fn try_recv(&self) -> Option<Loaded> {
        self.rx.try_recv().ok()
    }

    pub fn request(&self, path: PathBuf, wake: impl Fn() + Send + 'static) {
        let id = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen = self.gen.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(DEBOUNCE_MS.load(Ordering::Relaxed)));
            let cancelled = || gen.load(Ordering::SeqCst) != id;
            if cancelled() {
                return;
            }
            let doc = load_document(&path, &cancelled);
            if cancelled() {
                return;
            }
            let _ = tx.send(Loaded { generation: id, path, doc });
            wake();
        });
    }
}

fn e2s(e: std::io::Error) -> String {
    e.to_string()
}

fn looks_like_text(head: &[u8]) -> bool {
    if head.contains(&0) {
        return false;
    }
    match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(), // simple caractère coupé en fin de tampon
    }
}

fn load_document(path: &Path, cancelled: &dyn Fn() -> bool) -> Result<Document, String> {
    let max_edit = MAX_EDIT.load(Ordering::Relaxed);
    let max_image = MAX_IMAGE.load(Ordering::Relaxed);
    let max_dim = MAX_DIM.load(Ordering::Relaxed);
    let hex_bytes = HEX.load(Ordering::Relaxed);
    let meta = fs::metadata(path).map_err(e2s)?;
    if meta.is_dir() {
        return Err("C'est un dossier.".into());
    }
    let size = meta.len();
    let mut f = File::open(path).map_err(e2s)?;

    let mut head = vec![0u8; 8192];
    let n = f.read(&mut head).map_err(e2s)?;
    head.truncate(n);
    if cancelled() {
        return Err("annulé".into());
    }

    let mime = infer::get(&head).map(|k| k.mime_type()).unwrap_or("");

    // ── Image ──
    if mime.starts_with("image/") && size <= max_image {
        let bytes = fs::read(path).map_err(e2s)?;
        if cancelled() {
            return Err("annulé".into());
        }
        if let Ok(mut img) = image::load_from_memory(&bytes) {
            let (ow, oh) = (img.width(), img.height());
            if ow > max_dim || oh > max_dim {
                img = img.thumbnail(max_dim, max_dim);
            }
            if cancelled() {
                return Err("annulé".into());
            }
            let rgba = img.to_rgba8();
            let color = ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                rgba.as_raw(),
            );
            return Ok(Document::Image { color, w: ow, h: oh, size });
        }
    }

    // ── Texte / code ──
    let binary_mime = !mime.is_empty() && !mime.starts_with("text/") && !mime.starts_with("image/");
    if !binary_mime && looks_like_text(&head) {
        f.seek(SeekFrom::Start(0)).map_err(e2s)?;
        let mut buf = Vec::with_capacity(size.min(max_edit) as usize);
        // `Read::by_ref` explicite : `File` implémente aussi `Write` (appel ambigu sinon).
        Read::by_ref(&mut f).take(max_edit).read_to_end(&mut buf).map_err(e2s)?;
        if cancelled() {
            return Err("annulé".into());
        }
        let truncated = size > max_edit;
        let text = match String::from_utf8(buf) {
            Ok(s) => Some(s),
            Err(e) if truncated && e.utf8_error().error_len().is_none() => {
                let valid = e.utf8_error().valid_up_to();
                let mut b = e.into_bytes();
                b.truncate(valid);
                String::from_utf8(b).ok()
            }
            Err(_) => None, // pas de l'UTF-8 → affichage hexadécimal
        };
        if let Some(text) = text {
            let crlf_count = text.matches("\r\n").count();
            let lf_total = text.matches('\n').count();
            let crlf = crlf_count > 0 && crlf_count * 2 > lf_total;
            let text = if crlf_count > 0 { text.replace("\r\n", "\n") } else { text };
            let note = truncated.then(|| {
                format!(
                    "Fichier volumineux ({} Mo) : lecture seule, {} premiers Mo affichés.",
                    size / (1024 * 1024),
                    max_edit / (1024 * 1024)
                )
            });
            return Ok(Document::Text(TextData { text, crlf, read_only: truncated, size, note }));
        }
    }

    // ── Binaire : aperçu hexadécimal ──
    f.seek(SeekFrom::Start(0)).map_err(e2s)?;
    let mut buf = Vec::with_capacity(hex_bytes.min(size) as usize);
    Read::by_ref(&mut f).take(hex_bytes).read_to_end(&mut buf).map_err(e2s)?;
    Ok(Document::Binary(BinData {
        lines: hex_dump(&buf),
        size,
        kind: if mime.is_empty() { "binaire".into() } else { mime.into() },
        truncated: size > hex_bytes,
    }))
}

pub fn hex_dump(buf: &[u8]) -> Vec<String> {
    buf.chunks(16)
        .enumerate()
        .map(|(i, chunk)| {
            let mut hex = String::with_capacity(52);
            for (j, b) in chunk.iter().enumerate() {
                if j == 8 {
                    hex.push(' ');
                }
                let _ = write!(hex, "{b:02X} ");
            }
            let ascii: String = chunk.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
            format!("{:08X}  {:<49} {}", i * 16, hex, ascii)
        })
        .collect()
}

/// Sauvegarde atomique : fichier temporaire dans le même dossier puis renommage.
pub fn save_text(path: &Path, text: &str, crlf: bool) -> std::io::Result<()> {
    let data: String = if crlf { text.replace('\n', "\r\n") } else { text.to_owned() };
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".skript-tmp");
    let tmp = path.with_file_name(name);
    let result = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
