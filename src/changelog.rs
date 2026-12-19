//! Changelog : `CHANGELOG.md` (à la racine du dépôt) est embarqué dans l'exécutable et analysé
//! au lancement. Une seule source de vérité pour le dépôt GitHub et la fenêtre « Nouveautés ».
//!
//! Format attendu :
//! ```text
//! ## [0.2.0] — 2026-12-19
//! **Titre de la version**
//!
//! ### Nouveautés | Améliorations | Corrections
//! - élément
//! ```

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const RAW: &str = include_str!("../CHANGELOG.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Improved,
    Fixed,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::New => "Nouveau",
            Kind::Improved => "Amélioré",
            Kind::Fixed => "Corrigé",
        }
    }
}

pub struct Section {
    pub kind: Kind,
    pub items: Vec<String>,
}

pub struct Release {
    pub version: String,
    pub date: String,
    pub title: String,
    pub sections: Vec<Section>,
}

pub fn parse() -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    for raw in RAW.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("## [") {
            let (version, tail) = rest.split_once(']').unwrap_or((rest, ""));
            let date = tail.trim().trim_start_matches(['—', '-', '–']).trim().to_string();
            out.push(Release { version: version.trim().to_string(), date, title: String::new(), sections: Vec::new() });
        } else if let Some(rel) = out.last_mut() {
            if let Some(h) = line.strip_prefix("### ") {
                let h = h.trim().to_lowercase();
                let kind = if h.starts_with("nouv") {
                    Kind::New
                } else if h.starts_with("am") {
                    Kind::Improved
                } else {
                    Kind::Fixed
                };
                rel.sections.push(Section { kind, items: Vec::new() });
            } else if let Some(item) = line.strip_prefix("- ") {
                if let Some(sec) = rel.sections.last_mut() {
                    sec.items.push(item.trim().to_string());
                }
            } else if rel.title.is_empty() && rel.sections.is_empty() && line.starts_with("**") && line.ends_with("**") && line.len() > 4 {
                rel.title = line[2..line.len() - 2].to_string();
            }
        }
    }
    out
}
