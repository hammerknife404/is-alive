//! Embeds the icon, version info and application manifest in the Windows
//! .exe (Explorer, taskbar, Alt-Tab, DPI, no admin prompt). Other targets take the icon from the window or the AppImage.
//! Also lists every file under skills/ for `src/skills.rs` to embed, and
//! gzips egui's fonts for `src/fonts.rs`.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() {
    // Which version of the repository the app's links to its files name.
    // A release is built on main and tagged v<version> as it's published;
    // any other build (a pull request's, a local one) has no tag of its
    // version yet, so its links go to main rather than to a 404.
    println!("cargo:rerun-if-env-changed=GITHUB_REF");
    let release = std::env::var("GITHUB_REF")
        .is_ok_and(|r| r == "refs/heads/main" || r.starts_with("refs/tags/v"));
    let docs_ref = if release {
        format!(
            "v{}",
            std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
        )
    } else {
        "main".to_string()
    };
    println!("cargo:rustc-env=IS_ALIVE_DOCS_REF={docs_ref}");
    println!("cargo:rerun-if-changed=assets/is-alive.ico");
    println!("cargo:rerun-if-changed=packaging/windows/is-alive.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/is-alive.ico")
            // What Explorer shows under Properties → Details, and in the
            // taskbar and Task Manager (FileDescription).
            .set("ProductName", "is-alive")
            .set("FileDescription", "is-alive network tester")
            .set("InternalName", "is-alive")
            .set("OriginalFilename", "is-alive.exe")
            .set("CompanyName", "hammerknife404")
            .set("LegalCopyright", "Copyright 2026 hammerknife404")
            // Windows 10/11, per-monitor DPI, long paths, current-style
            // dialogs, and no administrator prompt.
            .set_manifest_file("packaging/windows/is-alive.manifest");
        res.compile()
            .expect("failed to embed Windows icon and manifest");
    }
    skills();
    fonts();
}

/// egui's four fonts, each gzipped into OUT_DIR as `<name>.ttf.gz`. Stored
/// raw (eframe's `default_fonts`) they're 1.41 MB of the .exe; gzipped,
/// 0.78 MB. `src/fonts.rs` inflates them once, at startup.
fn fonts() {
    use std::io::Write as _;
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for (name, ttf) in [
        ("Hack-Regular", epaint_default_fonts::HACK_REGULAR),
        (
            "NotoEmoji-Regular",
            epaint_default_fonts::NOTO_EMOJI_REGULAR,
        ),
        ("Ubuntu-Light", epaint_default_fonts::UBUNTU_LIGHT),
        ("emoji-icon-font", epaint_default_fonts::EMOJI_ICON),
    ] {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        gz.write_all(ttf).expect("gzip a font");
        let gz = gz.finish().expect("gzip a font");
        std::fs::write(out.join(format!("{name}.ttf.gz")), gz).expect("write a font");
    }
}

/// `skills.rs` in OUT_DIR: `FILES`, each file under skills/ as
/// (path relative to skills/, bytes), in a fixed order.
fn skills() {
    println!("cargo:rerun-if-changed=skills");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let mut out = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for f in &files {
        let rel = f
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        writeln!(
            out,
            "    ({rel:?}, include_bytes!({:?})),",
            f.display().to_string()
        )
        .unwrap();
    }
    out += "];\n";
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("skills.rs");
    std::fs::write(dest, out).expect("write skills.rs");
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        if name == "__pycache__" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        // The entry itself, not what a link points at: a link loop would
        // recurse for ever, and a link out of skills/ would embed a file
        // from elsewhere in every build.
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk(&p, out);
        } else if kind.is_file() {
            out.push(p);
        }
    }
}
