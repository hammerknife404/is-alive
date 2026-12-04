//! Fonts for Notes and the text viewer: egui's own Sans and Mono, plus the
//! log-friendly monospace fonts this computer already has (Consolas,
//! Cascadia Mono, DejaVu Sans Mono…), read from disk only when picked.
//! The one font of the app's own is two emoji egui's lack: 🛜 Wi-Fi and 🗄
//! drawn as a server rack (scripts/make-icon-font.py draws them).
//!
//! egui's fonts are built in gzipped (build.rs), not raw as eframe's
//! `default_fonts` would: 0.64 MB less in the .exe. They're inflated once,
//! the first time [`definitions`] is called.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontTweak};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const SANS: &str = "Sans";
pub const MONO: &str = "Mono";

const ICONS: &str = "is-alive-icons";

/// egui's four fonts by the names egui gives them, inflated once. The
/// tweaks are egui's own (`FontDefinitions::default` with `default_fonts`).
fn eguis_fonts() -> &'static [(&'static str, Arc<FontData>); 4] {
    static FONTS: OnceLock<[(&str, Arc<FontData>); 4]> = OnceLock::new();
    fn inflate(gz: &[u8]) -> FontData {
        let mut ttf = Vec::new();
        flate2::read::GzDecoder::new(gz)
            .read_to_end(&mut ttf)
            .expect("a font built into the app inflates");
        FontData::from_owned(ttf)
    }
    let gz = |name| match name {
        "Hack" => &include_bytes!(concat!(env!("OUT_DIR"), "/Hack-Regular.ttf.gz"))[..],
        "NotoEmoji-Regular" => {
            include_bytes!(concat!(env!("OUT_DIR"), "/NotoEmoji-Regular.ttf.gz"))
        }
        "Ubuntu-Light" => include_bytes!(concat!(env!("OUT_DIR"), "/Ubuntu-Light.ttf.gz")),
        _ => include_bytes!(concat!(env!("OUT_DIR"), "/emoji-icon-font.ttf.gz")),
    };
    FONTS.get_or_init(|| {
        let scale = |s: f32| FontTweak {
            scale: s,
            ..Default::default()
        };
        [
            ("Hack", Arc::new(inflate(gz("Hack")))),
            // egui's: "Make smaller".
            (
                "NotoEmoji-Regular",
                Arc::new(inflate(gz("NotoEmoji-Regular")).tweak(scale(0.81))),
            ),
            ("Ubuntu-Light", Arc::new(inflate(gz("Ubuntu-Light")))),
            (
                "emoji-icon-font",
                Arc::new(inflate(gz("emoji-icon-font")).tweak(scale(0.90))),
            ),
        ]
    })
}

/// What `FontDefinitions::default()` is with eframe's `default_fonts`:
/// the same fonts, tweaks and order, from the gzipped copies.
fn eguis_definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::empty();
    for (name, data) in eguis_fonts() {
        defs.font_data.insert((*name).into(), data.clone());
    }
    // egui's order: its mono or sans first, then the two emoji fonts.
    let chain = |first: &[&str]| -> Vec<String> {
        first
            .iter()
            .chain(&["NotoEmoji-Regular", "emoji-icon-font"])
            .map(|n| (*n).to_string())
            .collect()
    };
    defs.families
        .insert(FontFamily::Monospace, chain(&["Hack", "Ubuntu-Light"]));
    defs.families
        .insert(FontFamily::Proportional, chain(&["Ubuntu-Light"]));
    defs
}

/// egui's own fonts with the app's icons ahead of its emoji, for every
/// text in the app. Proportional text falls back to egui's monospace font
/// last: its sans (Ubuntu Light) has no arrows (→ ← ↑ ↓ ⇄), box-drawing
/// lines or ▲ ▼ ◆, which a map's text often carries, and they'd show as boxes.
pub fn definitions() -> FontDefinitions {
    let mut defs = eguis_definitions();
    let icons = FontData::from_static(include_bytes!("../assets/icons.ttf")).tweak(FontTweak {
        // As egui's Noto Emoji, whose sizes the icons are drawn to.
        scale: 0.81,
        ..Default::default()
    });
    defs.font_data.insert(ICONS.into(), icons.into());
    for fam in [FontFamily::Proportional, FontFamily::Monospace] {
        let chain = defs.families.entry(fam).or_default();
        let at = chain
            .iter()
            .position(|n| n == "NotoEmoji-Regular")
            .unwrap_or(chain.len());
        chain.insert(at, ICONS.into());
    }
    let sans = defs.families.entry(FontFamily::Proportional).or_default();
    if !sans.iter().any(|n| n == "Hack") {
        sans.push("Hack".into());
    }
    defs
}

/// (name shown, file names it ships as), in menu order.
const KNOWN: &[(&str, &[&str])] = &[
    ("Consolas", &["consola.ttf"]),
    (
        "Cascadia Mono",
        &[
            "CascadiaMono.ttf",
            "CascadiaMono-Regular.ttf",
            "CascadiaMono-Regular.otf",
        ],
    ),
    (
        "JetBrains Mono",
        &["JetBrainsMono-Regular.ttf", "JetBrainsMono-Regular.otf"],
    ),
    ("DejaVu Sans Mono", &["DejaVuSansMono.ttf"]),
    ("Liberation Mono", &["LiberationMono-Regular.ttf"]),
    ("Noto Sans Mono", &["NotoSansMono-Regular.ttf"]),
    (
        "Fira Mono",
        &["FiraMono-Regular.ttf", "FiraMono-Regular.otf"],
    ),
    (
        "Source Code Pro",
        &["SourceCodePro-Regular.ttf", "SourceCodePro-Regular.otf"],
    ),
    (
        "Ubuntu Mono",
        &["UbuntuMono-R.ttf", "UbuntuMono-Regular.ttf"],
    ),
    ("Lucida Console", &["lucon.ttf"]),
    ("Courier New", &["cour.ttf"]),
];

/// Folders fonts are installed in.
fn dirs() -> Vec<PathBuf> {
    let mut d = Vec::new();
    if cfg!(windows) {
        let root = std::env::var_os("WINDIR").map_or(PathBuf::from(r"C:\Windows"), PathBuf::from);
        d.push(root.join("Fonts"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            d.push(PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
        }
    } else {
        d.push("/usr/share/fonts".into());
        d.push("/usr/local/share/fonts".into());
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            d.push(home.join(".local/share/fonts"));
            d.push(home.join(".fonts"));
        }
    }
    d
}

/// Every known font file under `dir`, a few folders deep.
fn scan(dir: &Path, depth: u8, found: &mut Vec<(&'static str, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                scan(&p, depth - 1, found);
            }
            continue;
        }
        let Some(file) = p.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        for (name, files) in KNOWN {
            if files.iter().any(|f| f.eq_ignore_ascii_case(file))
                && !found.iter().any(|(n, _)| n == name)
            {
                found.push((name, p.clone()));
            }
        }
    }
}

/// The installed fonts from `KNOWN`, in menu order; looked up once.
fn installed() -> &'static [(&'static str, PathBuf)] {
    static FOUND: OnceLock<Vec<(&'static str, PathBuf)>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let mut found = Vec::new();
        for d in dirs() {
            scan(&d, 4, &mut found);
        }
        found.sort_by_key(|(n, _)| KNOWN.iter().position(|(k, _)| k == n));
        found
    })
}

/// Every font the menu offers: Sans, Mono, then what's installed.
pub fn names() -> Vec<&'static str> {
    [SANS, MONO]
        .into_iter()
        .chain(installed().iter().map(|(n, _)| *n))
        .collect()
}

/// The font that's been loaded into egui, if any besides its own.
static LOADED: Mutex<Option<String>> = Mutex::new(None);

/// The family to draw `name` in, loading it from disk the first time.
/// Anything that can't be loaded falls back to Mono.
/// Fonts that wouldn't load, by name: Mono instead, without trying again.
static BAD: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// `path`'s bytes when they're a font egui can load: a file, not a device or
/// a pipe, not absurdly big, and one the font reader takes. egui panics on
/// a font it can't read (a 0-byte or cut-short file with a known name),
/// and the chosen font is saved, so Notes would crash at every start.
fn readable_font(path: &std::path::Path) -> Option<Vec<u8>> {
    let font_file = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= 64 << 20);
    let bytes = font_file.then(|| std::fs::read(path).ok()).flatten()?;
    // What egui itself asks of it, face 0 as FontData has it.
    skrifa::FontRef::from_index(&bytes, 0)
        .is_ok()
        .then_some(bytes)
}

pub fn family(ctx: &egui::Context, name: &str) -> FontFamily {
    match name {
        SANS => return FontFamily::Proportional,
        MONO => return FontFamily::Monospace,
        _ => {}
    }
    let Ok(mut loaded) = LOADED.lock() else {
        return FontFamily::Monospace;
    };
    let wanted = FontFamily::Name(name.into());
    if loaded.as_deref() == Some(name) {
        // set_fonts takes effect from the next frame: until egui has the
        // family, draw in Mono rather than ask for a font it can't find.
        return if ctx.fonts(|f| f.definitions().families.contains_key(&wanted)) {
            wanted
        } else {
            ctx.request_repaint();
            FontFamily::Monospace
        };
    }
    let Some((_, path)) = installed().iter().find(|(n, _)| *n == name) else {
        return FontFamily::Monospace;
    };
    // One that wouldn't load isn't read again every frame.
    let mut bad = BAD.lock().unwrap_or_else(|e| e.into_inner());
    if bad.contains(name) {
        return FontFamily::Monospace;
    }
    let Some(bytes) = readable_font(path) else {
        bad.insert(name.to_string());
        return FontFamily::Monospace;
    };
    let mut defs = definitions();
    defs.font_data
        .insert(name.into(), FontData::from_owned(bytes).into());
    // Its own glyphs first, then egui's for anything it lacks (emoji too).
    let mut chain = vec![name.to_string()];
    chain.extend(defs.families[&FontFamily::Monospace].iter().cloned());
    defs.families.insert(FontFamily::Name(name.into()), chain);
    ctx.set_fonts(defs);
    *loaded = Some(name.to_string());
    ctx.request_repaint();
    FontFamily::Monospace
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_known_files_by_name_only() {
        let dir = std::env::temp_dir().join(format!("is-alive-fonts-{}", std::process::id()));
        let sub = dir.join("truetype/dejavu");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("DejaVuSansMono.ttf"), b"x").unwrap();
        std::fs::write(dir.join("CONSOLA.TTF"), b"x").unwrap();
        std::fs::write(dir.join("Arial.ttf"), b"x").unwrap();
        let mut found = Vec::new();
        scan(&dir, 4, &mut found);
        let names: Vec<_> = found.iter().map(|(n, _)| *n).collect();
        assert!(names.contains(&"DejaVu Sans Mono") && names.contains(&"Consolas"));
        assert_eq!(names.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file with a font's name that isn't a font (empty, cut short) is
    /// refused before egui sees it: egui would panic, every frame Notes is
    /// open. A real font passes.
    #[test]
    fn a_broken_font_file_is_refused() {
        let dir = std::env::temp_dir().join(format!("is-alive-badfont-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, data) in [
            ("empty.ttf", &b""[..]),
            ("cut.ttf", &b"\0\x01\0\0\0\x0c"[..]),
        ] {
            let p = dir.join(name);
            std::fs::write(&p, data).unwrap();
            assert!(readable_font(&p).is_none(), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        // egui's own font, written out, reads.
        let defs = egui::FontDefinitions::default();
        let (_, data) = defs.font_data.iter().next().unwrap();
        let p = std::env::temp_dir().join(format!("is-alive-goodfont-{}.ttf", std::process::id()));
        std::fs::write(&p, &*data.font).unwrap();
        assert!(readable_font(&p).is_some());
        let _ = std::fs::remove_file(&p);
    }

    /// The gzipped fonts are egui's own, byte for byte, with egui's tweaks
    /// and order: dropping `default_fonts` changed nothing on screen. Tests
    /// still build with `default_fonts` (a dev-dependency), so
    /// `FontDefinitions::default()` here is egui's. After an egui update,
    /// this fails until build.rs's `epaint_default_fonts` follows it.
    #[test]
    fn fonts_match_eguis_own() {
        let ours = eguis_definitions();
        let eguis = egui::FontDefinitions::default();
        assert_eq!(
            ours.families, eguis.families,
            "same fonts in the same order"
        );
        for (name, data) in &eguis.font_data {
            assert!(
                ours.font_data.get(name) == Some(data),
                "{name}: same bytes and tweak"
            );
        }
        assert_eq!(ours.font_data.len(), eguis.font_data.len());
        // And the app's set adds only its icons (and Hack behind sans).
        let app = definitions();
        assert_eq!(app.font_data.len(), eguis.font_data.len() + 1);
        assert!(app.font_data.contains_key(ICONS));
    }

    /// Only tests have `FontDefinitions::default()`'s fonts: in the
    /// shipped build it's empty, and text drawn from it would panic.
    #[test]
    fn the_app_never_asks_for_eguis_default_fonts() {
        fn walk(dir: &Path, hits: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, hits);
                } else if p.extension().is_some_and(|x| x == "rs")
                    && !p.ends_with("fonts.rs")
                    && std::fs::read_to_string(&p)
                        .unwrap()
                        .contains("FontDefinitions::default()")
                {
                    hits.push(p.display().to_string());
                }
            }
        }
        let mut hits = Vec::new();
        walk(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut hits,
        );
        assert!(hits.is_empty(), "use fonts::definitions() in {hits:?}");
    }

    #[test]
    fn unknown_or_builtin_names_fall_back() {
        let ctx = egui::Context::default();
        assert_eq!(family(&ctx, SANS), FontFamily::Proportional);
        assert_eq!(family(&ctx, MONO), FontFamily::Monospace);
        assert_eq!(family(&ctx, "No Such Font"), FontFamily::Monospace);
        assert_eq!(&names()[..2], [SANS, MONO]);
    }
}
