//! Génère l'icône de l'application depuis assets/logo.svg :
//!  - OUT_DIR/icon256.png  : icône de fenêtre (incluse dans l'exécutable via include_bytes!)
//!  - OUT_DIR/app.ico + assets/app.ico : icône multi-résolution (16 → 256 px), embarquée
//!    dans le .exe Windows avec le manifeste DPI-aware (via winres).

use std::{env, error::Error, fs, path::PathBuf};

use resvg::{tiny_skia, usvg};

fn render(tree: &usvg::Tree, px: u32) -> Result<ico::IconImage, Box<dyn Error>> {
    let mut pixmap = tiny_skia::Pixmap::new(px, px).ok_or("pixmap invalide")?;
    let size = tree.size();
    let transform = tiny_skia::Transform::from_scale(px as f32 / size.width(), px as f32 / size.height());
    resvg::render(tree, transform, &mut pixmap.as_mut());

    // tiny-skia stocke en alpha pré-multiplié : on repasse en RGBA « droit » pour ico.
    let mut rgba = Vec::with_capacity((px * px * 4) as usize);
    for p in pixmap.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(ico::IconImage::from_rgba_data(px, px, rgba))
}

fn run() -> Result<(), Box<dyn Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    let svg = fs::read(manifest_dir.join("assets/logo.svg"))?;
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default())?;

    // PNG 256 px (icône de fenêtre, toutes plateformes)
    let big = render(&tree, 256)?;
    big.write_png(fs::File::create(out_dir.join("icon256.png"))?)?;

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
        for s in [16u32, 24, 32, 48, 64, 128, 256] {
            dir.add_entry(ico::IconDirEntry::encode(&render(&tree, s)?)?);
        }
        let ico_path = out_dir.join("app.ico");
        dir.write(fs::File::create(&ico_path)?)?;
        // Copie pour Inno Setup (SetupIconFile) — ignorée par git.
        let _ = fs::copy(&ico_path, manifest_dir.join("assets/app.ico"));
        embed_windows_resources(&ico_path, &manifest_dir)?;
    }
    Ok(())
}

#[cfg(windows)]
fn embed_windows_resources(ico: &std::path::Path, manifest_dir: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let mut res = winres::WindowsResource::new();
    res.set_icon(ico.to_str().ok_or("chemin icône non UTF-8")?);
    res.set_manifest_file(manifest_dir.join("assets/app.manifest").to_str().ok_or("chemin manifeste non UTF-8")?);
    res.set("ProductName", "Skript Drive");
    res.set("FileDescription", "Skript Drive — explorateur de fichiers");
    res.set("CompanyName", "Skript Apps");
    res.set("LegalCopyright", "© Skript Apps");
    res.compile()?;
    Ok(())
}

#[cfg(not(windows))]
fn embed_windows_resources(_: &std::path::Path, _: &std::path::Path) -> Result<(), Box<dyn Error>> {
    // Compilation croisée depuis un hôte non-Windows : pas d'embarquement de ressources.
    Ok(())
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/logo.svg");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if let Err(e) = run() {
        panic!("build.rs : {e}");
    }
}
