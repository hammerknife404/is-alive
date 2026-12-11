use crate::job::{Job, pump};
use crate::widgets;
use crate::{mapnetwork, meraki, sonicwall, unifi};
use eframe::egui::{self, Ui};
use std::path::{Path, PathBuf};

/// A converted config, by what the file turned out to be.
enum Export {
    Unifi(unifi::Report),
    SonicWall(sonicwall::Report),
    Map(Box<mapnetwork::Doc>),
    Meraki(meraki::Report),
}

impl Export {
    fn headline(&self) -> String {
        use widgets::plural;
        match self {
            Export::Unifi(r) => format!(
                "UniFi: {}, {}, {}, {}{}",
                plural(r.sites.len(), "site", "sites"),
                plural(r.count("device"), "device", "devices"),
                plural(r.count("networkconf"), "network", "networks"),
                plural(r.count("wlanconf"), "WLAN", "WLANs"),
                match r.clients {
                    unifi::Clients::None => String::new(),
                    c => format!(
                        ", {}, {}",
                        plural(r.count(unifi::CLIENTS), "client", "clients"),
                        c.label()
                    ),
                }
            ),
            Export::SonicWall(r) => format!(
                "SonicWall: {}, {}, {}, {}",
                plural(r.count("interfaces"), "interface", "interfaces"),
                plural(
                    r.count("address objects"),
                    "address object",
                    "address objects"
                ),
                plural(r.count("access rules"), "access rule", "access rules"),
                plural(r.count("NAT rules"), "NAT rule", "NAT rules"),
            ),
            Export::Meraki(r) => format!(
                "Meraki: {}, {}, {}, {}, {}",
                plural(r.count("networks"), "network", "networks"),
                plural(r.count("devices"), "device", "devices"),
                plural(r.count("VLANs"), "VLAN", "VLANs"),
                plural(r.count("firewall rules"), "firewall rule", "firewall rules"),
                plural(r.count("port forwards"), "port forward", "port forwards"),
            ),
            Export::Map(d) => format!(
                "/mapnetwork map: {}: {}, {}, {}",
                if d.title.is_empty() {
                    "untitled"
                } else {
                    &d.title
                },
                plural(d.nodes.len(), "device", "devices"),
                plural(d.edges.len(), "link", "links"),
                plural(d.actions.len(), "finding", "findings"),
            ),
        }
    }

    fn summary(&self) -> String {
        match self {
            Export::Unifi(r) => r.summary(),
            Export::SonicWall(r) => r.summary(),
            Export::Meraki(r) => r.summary(),
            Export::Map(d) => d.summary(),
        }
    }

    /// Secret values the conversion stripped, held in memory only.
    fn secrets(&self) -> &[String] {
        match self {
            Export::Unifi(r) => &r.secrets,
            Export::SonicWall(r) => &r.secrets,
            Export::Meraki(r) => &r.secrets,
            Export::Map(_) => &[],
        }
    }

    /// What Save JSON writes. A UniFi backup was read with `clients`
    /// already; a Meraki export's DHCP reservation names follow it here.
    fn json(&self, clients: unifi::Clients) -> String {
        match self {
            Export::Unifi(r) => r.json.clone(),
            Export::SonicWall(r) => r.json.clone(),
            Export::Meraki(r) => r.json_for(clients),
            Export::Map(d) => d.json.clone(),
        }
    }

    /// Its sub-tab's label.
    fn tab(&self) -> &'static str {
        match self {
            Export::Unifi(_) => "UniFi",
            Export::SonicWall(r) if r.format.contains(".wri") => "SonicWall report",
            Export::SonicWall(_) => "SonicWall",
            Export::Meraki(_) => "Meraki",
            Export::Map(_) => "/mapnetwork map",
        }
    }

    /// Output file suffix, naming the skill it's for.
    fn suffix(&self) -> &'static str {
        match self {
            Export::Unifi(_) => "unifidump",
            Export::SonicWall(_) => "sonicwall",
            Export::Meraki(_) => "meraki",
            Export::Map(_) => "mapnetwork",
        }
    }

    fn hint(&self) -> &'static str {
        match self {
            Export::Unifi(_) => "Save the sanitized export to hand to /unifidump",
            Export::SonicWall(_) | Export::Meraki(_) => {
                "Save the sanitized config to hand to /mapnetwork"
            }
            Export::Map(_) => "Save the map's devices, links and findings as JSON",
        }
    }
}

struct Slot {
    path: PathBuf,
    export: Export,
}

/// Sub-tabs shown side by side; older files fold into a menu.
const TABS: usize = 6;

impl Slot {
    /// "SonicWall · fw-main", short enough for a sub-tab.
    fn label(&self) -> String {
        // "fw-main.dc.html" → "fw-main".
        let name = file_name(&self.path);
        let stem = match name.split_once('.') {
            Some((s, _)) if !s.is_empty() => s.to_string(),
            _ => name,
        };
        let stem: String = if stem.chars().count() > 22 {
            stem.chars().take(21).collect::<String>() + "…"
        } else {
            stem
        };
        let kind = match self.export {
            Export::Map(_) => "Map",
            _ => self.export.tab(),
        };
        format!("{kind} · {stem}")
    }
}

/// Files to read, waiting for the read under way. `user`: opened by the
/// user (a pick, a drop, Open with), not a site's own configs read again.
struct Batch {
    paths: Vec<PathBuf>,
    user: bool,
}

enum Ev {
    Picked(PathBuf),
    Done(PathBuf, Box<Result<Export, String>>),
    /// A saved map (is-alive's own): the Map tab keeps it.
    SavedMap(PathBuf, Vec<u8>),
    /// A problem with no one file to name.
    Failed(String),
}

/// What Config Export asks the app to do.
pub enum Ask {
    /// Go to the Map, which draws the file shown now.
    ShowOnMap,
    /// Open the Claude Handoff at its Configs step.
    Handoff,
}

#[derive(Default)]
pub struct ExportTool {
    /// None by default here: client hostnames are often people's names.
    clients: unifi::Clients,
    job: Option<Job<Ev>>,
    /// File being read while the job runs.
    pending: Option<PathBuf>,
    /// Every file converted, in the order opened; each has its own sub-tab.
    /// Opening a file again replaces its result and moves it to the end.
    slots: Vec<Slot>,
    /// Every loaded file's stripped secret values, for Notes to redact.
    secrets: Vec<String>,
    /// The slot whose sub-tab is showing: the one opened last, until
    /// another tab is picked.
    shown: usize,
    err: Option<String>,
    /// Counts loads, so the map can tell a file read again from the same
    /// file unchanged.
    generation: u64,
    /// Files the last load couldn't read or convert.
    failed: Vec<String>,
    /// Files that are there but couldn't be read, until one reads or Clear map:
    /// a site keeps remembering them, to try again next time.
    unread: Vec<PathBuf>,
    /// Saved maps opened here or dropped, for the Map tab to take.
    saved_maps: Vec<(PathBuf, Vec<u8>)>,
    /// Open…'s file dialog while it's open. The files picked are read as
    /// a drop is: at once, or after the read under way.
    picking: Option<Job<Vec<PathBuf>>>,
    /// Reads waiting for the one under way to finish, in the order asked.
    queued: Vec<Batch>,
    /// The read under way is the user's (see `Batch`).
    user: bool,
    /// A file the user opened that the Map draws has been read, since
    /// `take_opened` last asked.
    opened: bool,
    /// What to tell a user who isn't looking at this tab, since
    /// `take_notices` last asked: each file that couldn't be read, and a
    /// Meraki config opened (the Map doesn't draw it). (text, good news).
    notices: Vec<(String, bool)>,
}

/// What a Site Bundle opened here (one with no /mapnetwork map in it yet)
/// is, and what to open instead.
pub const BUNDLE: &str = "that's a Claude Handoff zip. Open the backups and exports it \
was made from, or the map Claude made from it (a .dc.html)";

/// Largest SonicWall, Meraki or map file read; only a UniFi backup (whose
/// database can run to hundreds of MB) may be bigger.
const TEXT_MAX: usize = 256 << 20;

/// Most files converted from one pick or drop.
const OPEN_MAX: usize = 16;

/// Add a line to the errors shown.
fn add_err(err: &mut Option<String>, e: String) {
    *err = Some(match err.take() {
        Some(prev) => format!("{prev}\n{e}"),
        None => e,
    });
}

fn convert(data: Vec<u8>, clients: unifi::Clients) -> Result<Export, String> {
    if data.len() > TEXT_MAX {
        return unifi::convert(data, clients)
            .map(Export::Unifi)
            .map_err(|e| {
                if e.starts_with("not a UniFi backup") {
                    format!(
                        "not a UniFi backup, and larger ({} MB) than any SonicWall, Meraki or map \
file this reads",
                        TEXT_MAX >> 20
                    )
                } else {
                    e
                }
            });
    }
    if mapnetwork::sniff(&data) {
        return mapnetwork::parse(&data).map(|d| Export::Map(Box::new(d)));
    }
    // A site bundle (or any zip) holding the map /mapnetwork made from it.
    let in_zip = |ext: &str| {
        unifi::zip_find(&data, |n| n.to_lowercase().ends_with(ext))
            .ok()
            .flatten()
            .filter(|(_, html)| mapnetwork::sniff(html))
    };
    if let Some((name, html)) = in_zip(".dc.html").or_else(|| in_zip(".html")) {
        return mapnetwork::parse(&html)
            .map(|d| Export::Map(Box::new(d)))
            .map_err(|e| format!("{name}: {e}"));
    }
    if unifi::zip_find(&data, |n| n == "manifest.json")
        .ok()
        .flatten()
        .is_some_and(|(_, m)| String::from_utf8_lossy(&m).contains("is-alive site bundle"))
    {
        return Err(BUNDLE.into());
    }
    if sonicwall::sniff(&data) {
        sonicwall::convert(&data).map(Export::SonicWall)
    } else if let Some(r) = meraki::open(&data) {
        r.map(Export::Meraki)
    } else {
        unifi::convert(data, clients)
            .map(Export::Unifi)
            .map_err(|e| {
                if e.starts_with("not a UniFi backup") {
                    "not a UniFi backup (.unf, .unifi, db.gz), SonicWall settings export (.exp) or \
tech support report (.wri), Meraki API export (.json), or /mapnetwork map (.dc.html)"
                        .into()
                } else {
                    e
                }
            })
    }
}

/// A file read (`ok`) or not: one that couldn't be read is kept on the
/// list a site remembers until it reads, so the next visit tries it again.
/// Examples aren't a site's.
fn note_unread(unread: &mut Vec<PathBuf>, path: &Path, ok: bool) {
    if ok {
        unread.retain(|p| p != path);
    } else if crate::skills::example(path).is_none() && !unread.iter().any(|p| p == path) {
        unread.push(path.to_path_buf());
    }
}

/// "Client names: none / anonymized / full" picker; true when changed.
pub fn clients_choice(ui: &mut Ui, id: &str, clients: &mut unifi::Clients) -> bool {
    ui.label("Client names").on_hover_text(
        "How client devices' names go out: the UniFi client table (every device that has \
connected), and phones', laptops' and PCs' names in the sweep inventory and Meraki DHCP reservations",
    );
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(clients.label())
        .show_ui(ui, |ui| {
            for c in unifi::Clients::ALL {
                changed |= ui
                    .selectable_value(clients, c, c.label())
                    .on_hover_text(c.hint())
                    .changed();
            }
        });
    changed
}

/// Read a file to convert: a regular file no bigger than any backup can
/// be, so a device, a pipe or a huge file is refused rather than read.
pub fn read_input(p: &std::path::Path) -> Result<Vec<u8>, String> {
    if let Some(data) = crate::skills::example(p) {
        return Ok(data.to_vec());
    }
    let name = file_name(p);
    let meta = std::fs::metadata(p).map_err(|e| format!("{name}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{name}: not a regular file"));
    }
    if meta.len() > crate::unifi::MAX_INPUT as u64 {
        return Err(format!(
            "{name}: {} MB is larger than any backup or export this reads",
            meta.len() >> 20
        ));
    }
    std::fs::read(p).map_err(|e| format!("{name}: {e}"))
}

pub fn file_name(p: &std::path::Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

impl ExportTool {
    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// The UniFi backup opened last, and its conversion.
    pub fn unifi(&self) -> Option<(&PathBuf, &unifi::Report)> {
        self.unifis().last()
    }

    /// Every UniFi backup open, in the order opened, with its conversion.
    pub fn unifis(&self) -> impl Iterator<Item = (&PathBuf, &unifi::Report)> {
        self.slots.iter().filter_map(|s| match &s.export {
            Export::Unifi(r) => Some((&s.path, r)),
            _ => None,
        })
    }

    /// Every SonicWall export or report open, in the order opened.
    pub fn sonicwalls(&self) -> impl Iterator<Item = (&PathBuf, &sonicwall::Report)> {
        self.slots.iter().filter_map(|s| match &s.export {
            Export::SonicWall(r) => Some((&s.path, r)),
            _ => None,
        })
    }

    /// Every Meraki export open, in the order opened.
    pub fn merakis(&self) -> impl Iterator<Item = (&PathBuf, &meraki::Report)> {
        self.slots.iter().filter_map(|s| match &s.export {
            Export::Meraki(r) => Some((&s.path, r)),
            _ => None,
        })
    }

    /// Secret values from every loaded backup and export (memory only).
    pub fn secrets(&self) -> &[String] {
        &self.secrets
    }

    fn gather_secrets(&mut self) {
        let mut all: Vec<String> = self
            .slots
            .iter()
            .flat_map(|s| s.export.secrets().iter().cloned())
            .collect();
        all.sort();
        all.dedup();
        self.secrets = all;
    }

    /// Files the last load couldn't read or convert.
    pub fn failed(&self) -> &[String] {
        &self.failed
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The files the Map is drawn from, in the order opened: every UniFi
    /// backup and SonicWall export, and the /mapnetwork map opened last.
    pub fn map_sources(&self) -> Vec<PathBuf> {
        let map = self.mapnetwork().map(|m| m.0);
        self.slots
            .iter()
            .filter(|s| {
                matches!(s.export, Export::Unifi(_) | Export::SonicWall(_)) || Some(&s.path) == map
            })
            .map(|s| s.path.clone())
            .collect()
    }

    /// The /mapnetwork map opened last.
    pub fn mapnetwork(&self) -> Option<(&PathBuf, &mapnetwork::Doc)> {
        self.slots.iter().rev().find_map(|s| match &s.export {
            Export::Map(d) => Some((&s.path, &**d)),
            _ => None,
        })
    }

    /// Once a frame: the files the dialog gave, what the read under way
    /// found, and the next read waiting. True while one is under way.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let mut picked = None;
        pump(&mut self.picking, |p| picked = Some(p));
        if let Some(paths) = picked {
            self.open(ctx, paths);
        }
        let mut loaded = false;
        let user = self.user;
        let running = pump(&mut self.job, |ev| match ev {
            Ev::Picked(p) => self.pending = Some(p),
            Ev::Done(path, r) => match *r {
                Ok(export) => {
                    note_unread(&mut self.unread, &path, true);
                    if user {
                        if let Export::Meraki(_) = export {
                            self.notices.push((
                                format!(
                                    "{} is open in Config Export. Meraki configs go into the \
                                     Claude Handoff and JSON for Claude; the Map doesn't draw them",
                                    file_name(&path)
                                ),
                                true,
                            ));
                        } else {
                            self.opened = true;
                        }
                    }
                    self.shown = land(&mut self.slots, path, export);
                    loaded = true;
                }
                Err(e) => {
                    self.failed.push(file_name(&path));
                    note_unread(&mut self.unread, &path, false);
                    let e = format!("{}: {e}", file_name(&path));
                    self.notices.push((format!("Couldn't open {e}"), false));
                    add_err(&mut self.err, e);
                }
            },
            Ev::Failed(e) => {
                self.notices.push((e.clone(), false));
                add_err(&mut self.err, e);
            }
            Ev::SavedMap(path, data) => self.saved_maps.push((path, data)),
        });
        if loaded {
            self.gather_secrets();
            self.generation += 1;
        }
        if running {
            return true;
        }
        self.pending = None;
        // The next read waiting: its errors join this one's.
        if !self.queued.is_empty() {
            let b = self.queued.remove(0);
            self.start(ctx, b.paths, b.user);
            return true;
        }
        false
    }

    /// A saved map the Map couldn't open: said here with the other files
    /// that couldn't be read (the Map says so itself).
    pub fn refused(&mut self, path: &Path, e: &str) {
        add_err(&mut self.err, format!("{}: {e}", file_name(path)));
    }

    /// True once after a file the user opened (not a site's own configs
    /// read again) has been read, if the Map draws it: a saved map on show
    /// gives way to the live map, which has it.
    pub fn take_opened(&mut self) -> bool {
        std::mem::take(&mut self.opened)
    }

    /// What to tell the user if they aren't looking at Config Export: each
    /// file that couldn't be read and why, and Meraki configs opened. Taken
    /// every frame, so nothing old is told later.
    pub fn take_notices(&mut self) -> Vec<(String, bool)> {
        std::mem::take(&mut self.notices)
    }

    /// Open…'s file dialog is open.
    pub fn picking(&self) -> bool {
        self.picking.is_some()
    }

    /// The name of the file being read now, if one is.
    pub fn reading(&self) -> Option<String> {
        self.pending.as_deref().map(file_name)
    }

    /// Saved maps opened or dropped since last asked, for the Map tab.
    pub fn take_saved_maps(&mut self) -> Vec<(PathBuf, Vec<u8>)> {
        std::mem::take(&mut self.saved_maps)
    }

    /// Something is open (or being read): Map → Clear map has work to do.
    /// The files open here, examples left out: what a site remembers.
    pub fn open_paths(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self
            .slots
            .iter()
            .map(|s| s.path.clone())
            .filter(|p| crate::skills::example(p).is_none())
            .collect();
        v.dedup();
        v
    }

    /// What a site remembers: the files open here and those it couldn't
    /// read (to try again next time), examples left out.
    pub fn remembered_paths(&self) -> Vec<PathBuf> {
        let mut v = self.open_paths();
        for p in &self.unread {
            if !v.contains(p) {
                v.push(p.clone());
            }
        }
        v
    }

    /// How UniFi backups' client tables are read (Settings keeps it).
    pub fn clients(&self) -> unifi::Clients {
        self.clients
    }

    pub fn set_clients(&mut self, c: unifi::Clients) {
        self.clients = c;
    }

    pub fn has_files(&self) -> bool {
        !self.slots.is_empty() || self.job.is_some()
    }

    /// Map → Clear map: close every file (examples too) and drop a read
    /// under way. The UniFi client setting stays; Notes keeps hiding the
    /// secrets it was told of.
    pub fn clear(&mut self) {
        self.job = None;
        self.queued.clear();
        self.pending = None;
        self.slots.clear();
        self.unread.clear();
        self.shown = 0;
        self.err = None;
        self.failed.clear();
        self.gather_secrets();
        self.generation += 1;
    }

    /// Take the example maps out (a scan of a real network is starting, or
    /// the Examples menu's Close). True if one was open.
    pub fn close_examples(&mut self) -> bool {
        let before = self.slots.len();
        self.slots
            .retain(|s| crate::skills::example(&s.path).is_none());
        if self.slots.len() == before {
            return false;
        }
        self.shown = self.shown.min(self.slots.len().saturating_sub(1));
        self.gather_secrets();
        self.generation += 1;
        true
    }

    /// For tests elsewhere: example `i` open, as Map → Examples opens it.
    #[cfg(test)]
    pub fn with_example(i: usize) -> Self {
        let mut t = Self::default();
        let path = crate::skills::example_path(i);
        let data = crate::skills::example(&path).expect("example").to_vec();
        let export = convert(data, t.clients).expect("example converts");
        t.shown = land(&mut t.slots, path, export);
        t.generation += 1;
        t
    }

    /// An example map is open.
    pub fn example_open(&self) -> bool {
        self.slots
            .iter()
            .any(|s| crate::skills::example(&s.path).is_some())
    }

    /// Open one of the example maps (see `skills::EXAMPLES`).
    pub fn open_example(&mut self, ctx: &egui::Context, i: usize) {
        self.open(ctx, vec![crate::skills::example_path(i)]);
    }

    /// Convert files the user opened: dropped on the window, picked, or
    /// named on the command line. While another read is under way they
    /// wait their turn, and are read right after it.
    pub fn open(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        self.read(ctx, paths, true);
    }

    /// Read a site's own configs again (on start, a site switch, Reload):
    /// as `open`, but no saved map on show gives way for them.
    pub fn reopen(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        self.read(ctx, paths, false);
    }

    fn read(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, user: bool) {
        if paths.is_empty() {
            return;
        }
        if self.is_running() {
            self.queued.push(Batch { paths, user });
            return;
        }
        self.err = None;
        self.failed.clear();
        self.start(ctx, paths, user);
    }

    /// Open…: the file dialog, with every kind this reads (from here, or
    /// from the Map). What's picked is read as a drop is.
    pub fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.picking.is_some() {
            return;
        }
        self.picking = Some(Job::spawn(ctx, |tx| {
            let picked = rfd::FileDialog::new()
                .set_title("Open a backup, export or map")
                .add_filter(
                    "UniFi or SonicWall backup, Meraki config, /mapnetwork map or saved map",
                    &[
                        "unf", "unifi", "exp", "wri", "json", "html", "htm", "zip", "gz", "txt",
                    ],
                )
                .add_filter("All files", &["*"])
                .pick_files();
            if let Some(paths) = picked {
                tx.send(paths);
            }
        }));
    }

    /// Convert `paths` one after another. Each lands in a slot of its own,
    /// so every backup and export picked together shows, and the Map and
    /// Site Bundle take them all.
    fn start(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, user: bool) {
        self.user = user;
        let clients = self.clients;
        self.job = Some(Job::spawn(ctx, move |tx| {
            let more = paths.len().saturating_sub(OPEN_MAX);
            for path in paths.into_iter().take(OPEN_MAX) {
                tx.send(Ev::Picked(path.clone()));
                let r = match read_input(&path) {
                    Ok(data) if crate::map::view::saved::sniff(&data) => {
                        tx.send(Ev::SavedMap(path, data));
                        continue;
                    }
                    r => r.and_then(|data| convert(data, clients)),
                };
                tx.send(Ev::Done(path, Box::new(r)));
            }
            if more > 0 {
                tx.send(Ev::Failed(format!(
                    "{more} more file{} not opened: at most {OPEN_MAX} at a time",
                    if more == 1 { "" } else { "s" }
                )));
            }
        }));
    }

    /// Whether the Map draws the file at `i`: every UniFi backup and
    /// SonicWall export open, and the /mapnetwork map opened last.
    fn drawn(&self, i: usize) -> bool {
        match &self.slots[i].export {
            Export::Unifi(_) | Export::SonicWall(_) => true,
            Export::Map(_) => self.mapnetwork().map(|m| m.0) == Some(&self.slots[i].path),
            Export::Meraki(_) => false,
        }
    }

    /// Show on Map: the file at `i` is the one drawn. A /mapnetwork map
    /// moves to the end, as if opened last, so the Map draws it instead of
    /// the other; the rest are drawn already.
    fn draw(&mut self, i: usize) {
        if self.drawn(i) || !matches!(self.slots[i].export, Export::Map(_)) {
            return;
        }
        let s = self.slots.remove(i);
        self.slots.push(s);
        self.shown = self.slots.len() - 1;
        self.generation += 1;
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Ask> {
        let running = self.poll(ui.ctx());

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.picking(), widgets::primary("Open files…"))
                .on_hover_text(
                    "UniFi .unf / .unifi / db.gz, SonicWall .exp / .wri, Meraki API .json (or a zip \
                     of them), a /mapnetwork .dc.html, or a saved map's .json. Several at once, or \
                     drop them on the window.",
                )
                .on_disabled_hover_text("The file dialog is open")
                .clicked()
            {
                self.open_dialog(ui.ctx());
            }
            let toggled = ui
                .add_enabled_ui(!running, |ui| {
                    clients_choice(ui, "export_clients", &mut self.clients)
                })
                .inner;
            if toggled {
                // Every UniFi backup open is read again with the new setting.
                let backups: Vec<PathBuf> = self.unifis().map(|(p, _)| p.clone()).collect();
                self.reopen(ui.ctx(), backups);
            }
            if let Some(p) = &self.pending {
                widgets::spinner(ui);
                ui.add(egui::Label::new(egui::RichText::new(file_name(p)).weak()).truncate());
            }
        });
        ui.weak(
            "Reads configs on this computer for the Map and the Claude Handoff. Secrets are \
             stripped; nothing is sent.",
        );
        widgets::error(ui, &self.err);
        ui.separator();

        if self.slots.is_empty() {
            if !running
                && widgets::empty_state(
                    ui,
                    "Convert a config",
                    "Open or drop a UniFi backup, SonicWall .exp / .wri, Meraki .json, a /mapnetwork \
                     map or a saved map. The result is sanitized JSON for the skills. UniFi, SonicWall \
                     and /mapnetwork files draw the Map too; Meraki configs go into the Claude Handoff \
                     and JSON for Claude, but aren't drawn on the Map.",
                    &[("Open files…", "Pick one or more files", !self.picking())],
                )
                .is_some()
            {
                self.open_dialog(ui.ctx());
            }
            return None;
        }
        self.shown = self.shown.min(self.slots.len() - 1);
        // What a sub-tab's hover says of the Map.
        let on_map = |t: &Self, i: usize| match t.slots[i].export {
            Export::Meraki(_) => "Not drawn on the Map (Meraki)",
            Export::Map(_) if !t.drawn(i) => {
                "Not on the Map: the /mapnetwork map opened last is. Show on Map draws this one"
            }
            _ => "Drawn on the Map",
        };
        // One sub-tab per file; past TABS the oldest fold into a menu.
        ui.horizontal_wrapped(|ui| {
            let n = self.slots.len();
            let folded = n.saturating_sub(TABS);
            let mut pick = None;
            if folded > 0 {
                let shown_folded = self.shown < folded;
                let label = if shown_folded {
                    widgets::menu_label(&self.slots[self.shown].label())
                } else {
                    widgets::menu_label(&format!("{folded} more"))
                };
                ui.menu_button(label, |ui| {
                    for (i, s) in self.slots[..folded].iter().enumerate() {
                        if ui
                            .selectable_label(self.shown == i, s.label())
                            .on_hover_text(format!(
                                "{}\n{}\n{}",
                                s.export.headline(),
                                file_name(&s.path),
                                on_map(self, i)
                            ))
                            .clicked()
                        {
                            pick = Some(i);
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("Files opened earlier");
                ui.separator();
            }
            for (i, s) in self.slots.iter().enumerate().skip(folded) {
                let on = self.shown == i;
                let mut text = egui::RichText::new(s.label());
                if on {
                    text = text.color(crate::theme::accent()).strong();
                }
                if ui
                    .selectable_label(on, text)
                    .on_hover_text(format!(
                        "{}\n{}\n{}",
                        s.export.headline(),
                        file_name(&s.path),
                        on_map(self, i)
                    ))
                    .clicked()
                {
                    pick = Some(i);
                }
                // Which of the /mapnetwork maps open is the one drawn.
                if matches!(s.export, Export::Map(_)) && self.drawn(i) {
                    widgets::tag(ui, "on the Map")
                        .on_hover_text("The Map draws this map (the /mapnetwork map opened last)");
                }
            }
            if let Some(i) = pick {
                self.shown = i;
            }
        });
        ui.separator();
        let i = self.shown;
        let drawn = self.drawn(i);
        let clients = self.clients;
        let (mut close, mut draw, mut ask) = (false, false, None);
        let Slot { path, export: r } = &self.slots[i];
        let meraki = matches!(r, Export::Meraki(_));
        // What to do with this file; then what it holds.
        ui.horizontal(|ui| {
            let show = ui
                .add_enabled(
                    !meraki,
                    egui::Button::new("Show on Map").min_size(egui::vec2(0.0, widgets::TARGET_H)),
                )
                .on_hover_text(if drawn {
                    "Go to the Map, which draws this file"
                } else {
                    "Draw this map on the Map, in place of the other /mapnetwork map, and go there"
                })
                .on_disabled_hover_text(
                    "Meraki configs aren't drawn on the Map: they go into the Claude Handoff",
                );
            if show.clicked() {
                draw = true;
            }
            if ui
                .add(
                    egui::Button::new("Claude Handoff…")
                        .min_size(egui::vec2(0.0, widgets::TARGET_H)),
                )
                .on_hover_text(
                    "Hand this file to Claude with the site's sweep, notes and map: the Claude \
                     Handoff, at its Configs step",
                )
                .clicked()
            {
                ask = Some(Ask::Handoff);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Close")
                    .on_hover_text("Close this file; it stays on disk")
                    .clicked()
                {
                    close = true;
                }
                ui.add(egui::Label::new(egui::RichText::new(file_name(path)).weak()).truncate())
                    .on_hover_text(path.display().to_string());
            });
        });
        widgets::status_row(
            ui,
            |ui| {
                // Cut short, not covered, where the row lays out its
                // right side first.
                ui.add(egui::Label::new(egui::RichText::new(r.headline()).strong()).truncate());
            },
            |ui| {
                // Right to left: Save JSON…, then Copy.
                if ui.button("Save JSON…").on_hover_text(r.hint()).clicked() {
                    let stem = path
                        .file_stem()
                        .map_or("config".into(), |s| s.to_string_lossy().into_owned());
                    widgets::save_file(
                        format!("{stem}.{}.json", r.suffix()),
                        "JSON",
                        vec!["json"],
                        r.json(clients),
                    );
                }
                widgets::copy_button(ui, || r.summary());
            },
        );
        if meraki {
            ui.weak(
                "Not drawn on the Map: Meraki configs go into the Claude Handoff and Save JSON, \
                 for Claude",
            );
        }
        let n = r.secrets().len();
        if n > 0 {
            ui.weak(format!(
                "🔑 {} from this file hidden in Notes (kept in memory only)",
                widgets::plural(n, "secret", "secrets"),
            ));
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt(("export_summary", i))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(r.summary()).monospace()).selectable(true),
                );
            });
        if draw {
            self.draw(i);
            ask = Some(Ask::ShowOnMap);
        }
        if close {
            self.slots.remove(i);
            self.shown = self.shown.min(self.slots.len().saturating_sub(1));
            self.gather_secrets();
        }
        ask
    }
}

/// A file read goes in its own slot, at the end; its index. Opened again,
/// it moves to the end, so it is the one opened last and the Map shows it
/// (switching between two maps, or two examples, back and forth).
fn land(slots: &mut Vec<Slot>, path: PathBuf, export: Export) -> usize {
    slots.retain(|s| s.path != path);
    slots.push(Slot { path, export });
    slots.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = "<html>/* ===== SITE DATA ===== */ this.META = { title:'Acme' };\
        this.NODES = [ {id:'gw', kind:'GATEWAY', label:'GW'} ]; this.EDGES = [];\
        /* ===== END SITE DATA ===== */</html>";

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        crate::bundle::zip(files).unwrap()
    }

    fn kind(r: &Result<Export, String>) -> &'static str {
        match r {
            Ok(e) => e.tab(),
            Err(_) => "error",
        }
    }

    #[test]
    fn a_mapnetwork_page_is_a_map() {
        let r = convert(MAP.as_bytes().to_vec(), unifi::Clients::None);
        assert_eq!(kind(&r), "/mapnetwork map");
        assert!(r.unwrap().headline().contains("Acme: 1 device,"));
    }

    #[test]
    fn a_zip_holding_the_map_opens_the_map() {
        let z = zip(&[("manifest.json", b"{}"), ("acme.dc.html", MAP.as_bytes())]);
        assert_eq!(kind(&convert(z, unifi::Clients::None)), "/mapnetwork map");
    }

    /// A Site Bundle is made for Claude, not read back: opened, it says
    /// what it is and what to open instead. One holding the map Claude made
    /// opens that map (above).
    #[test]
    fn a_site_bundle_without_a_map_says_what_to_open() {
        let z = zip(&[
            ("manifest.json", br#"{"kind":"is-alive site bundle"}"#),
            ("unifi.unifidump.json", b"[]"),
        ]);
        let e = convert(z, unifi::Clients::None).err().unwrap();
        assert!(e.starts_with("that's a Claude Handoff zip"), "{e}");
        for what in [
            "backups and exports it was made from",
            "the map Claude made",
        ] {
            assert!(e.contains(what), "{what} missing from: {e}");
        }
    }

    /// Two MAP files on disk, `<tag>-a.dc.html` and `<tag>-b.dc.html`.
    fn two_maps(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("is-alive-export-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.dc.html"), dir.join("b.dc.html"));
        std::fs::write(&a, MAP).unwrap();
        std::fs::write(&b, MAP).unwrap();
        (dir, a, b)
    }

    /// Poll until every read, queued ones too, has finished.
    fn settle(ctx: &egui::Context, t: &mut ExportTool) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while t.poll(ctx) {
            assert!(std::time::Instant::now() < end, "still reading");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// A drop (or an example picked) while a read is under way isn't thrown
    /// away: it waits its turn and is read right after, its errors added to
    /// the first read's.
    #[test]
    fn a_drop_during_a_read_is_read_after_it() {
        let (dir, a, b) = two_maps("queue");
        let bad = dir.join("photo.jpg");
        std::fs::write(&bad, b"\xff\xd8\xff not a config").unwrap();
        let ctx = egui::Context::default();
        let mut t = ExportTool::default();
        t.open(&ctx, vec![a.clone(), bad.clone()]);
        assert!(t.is_running());
        t.open(&ctx, vec![b.clone()]);
        t.open_example(&ctx, 0);
        assert_eq!(t.queued.len(), 2, "both wait their turn");
        settle(&ctx, &mut t);
        let open: Vec<&PathBuf> = t.slots.iter().map(|s| &s.path).collect();
        assert_eq!(open, [&a, &b, &crate::skills::example_path(0)]);
        assert_eq!(t.failed(), ["photo.jpg"], "the first read's error is kept");
        assert!(t.take_opened(), "the Map draws what was opened");
        let notices = t.take_notices();
        assert_eq!(notices.len(), 1);
        assert!(
            notices[0]
                .0
                .starts_with("Couldn't open photo.jpg: not a UniFi backup")
        );
        assert!(!notices[0].1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A site's own configs read again aren't the user's: a saved map on
    /// show stays.
    #[test]
    fn a_sites_configs_read_again_arent_news() {
        let (dir, a, _) = two_maps("reopen");
        let ctx = egui::Context::default();
        let mut t = ExportTool::default();
        t.reopen(&ctx, vec![a]);
        settle(&ctx, &mut t);
        assert_eq!(t.slots.len(), 1);
        assert!(!t.take_opened());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sonicwall_export_is_read_as_one() {
        let exp: String = (0..12)
            .map(|i| format!("iface_name_{i}=X{i}&interface_Zone_{i}=LAN&"))
            .collect::<String>()
            + "shortProdName=TZ%20470&firmwareVersion=SonicOS%207.0.1";
        let r = convert(exp.into_bytes(), unifi::Clients::None);
        assert_eq!(kind(&r), "SonicWall");
        let e = r.unwrap();
        assert_eq!(e.suffix(), "sonicwall");
        assert!(e.headline().starts_with("SonicWall: "));
    }

    #[test]
    fn anything_else_names_every_format_it_takes() {
        let e = convert(b"just some text".to_vec(), unifi::Clients::None)
            .err()
            .unwrap();
        for f in [".unf", ".exp", ".wri", ".json", ".dc.html"] {
            assert!(e.contains(f), "{f} missing from: {e}");
        }
    }

    #[test]
    fn sub_tab_labels_are_short() {
        let map = |path: &str| Slot {
            path: PathBuf::from(path),
            export: convert(MAP.as_bytes().to_vec(), unifi::Clients::None).unwrap(),
        };
        assert_eq!(map("/x/fw-main.dc.html").label(), "Map · fw-main");
        let long = map("/x/a-very-long-site-name-for-a-map.dc.html").label();
        // 21 characters and an ellipsis, so the sub-tab stays narrow.
        assert_eq!(long, "Map · a-very-long-site-name…");
    }

    #[test]
    fn a_file_opened_again_is_the_one_the_map_shows() {
        let mut t = ExportTool::default();
        let map = || convert(MAP.as_bytes().to_vec(), unifi::Clients::None).unwrap();
        t.shown = land(&mut t.slots, PathBuf::from("/x/a.dc.html"), map());
        t.shown = land(&mut t.slots, PathBuf::from("/x/b.dc.html"), map());
        assert_eq!(t.mapnetwork().unwrap().0, &PathBuf::from("/x/b.dc.html"));
        t.shown = land(&mut t.slots, PathBuf::from("/x/a.dc.html"), map());
        assert_eq!(t.mapnetwork().unwrap().0, &PathBuf::from("/x/a.dc.html"));
        assert_eq!(t.slots.len(), 2);
        assert_eq!(t.shown, 1);
    }

    /// Two firewalls' exports open: both feed the Map and the bundle, in the
    /// order opened, and Reload reads both again.
    #[test]
    fn every_export_open_is_a_map_source() {
        let exp = |name: &str| {
            let text = (0..12)
                .map(|i| format!("iface_name_{i}=X{i}&interface_Zone_{i}=LAN&"))
                .collect::<String>()
                + &format!("shortProdName=TZ%20270&firewallName={name}");
            convert(text.into_bytes(), unifi::Clients::None).unwrap()
        };
        let mut t = ExportTool::default();
        let map = || convert(MAP.as_bytes().to_vec(), unifi::Clients::None).unwrap();
        t.shown = land(
            &mut t.slots,
            PathBuf::from("/x/fw-north.exp"),
            exp("fw-north"),
        );
        t.shown = land(&mut t.slots, PathBuf::from("/x/old.dc.html"), map());
        t.shown = land(
            &mut t.slots,
            PathBuf::from("/x/fw-south.wri"),
            exp("fw-south"),
        );
        t.shown = land(&mut t.slots, PathBuf::from("/x/new.dc.html"), map());
        let names: Vec<String> = t.sonicwalls().map(|(p, _)| file_name(p)).collect();
        assert_eq!(names, ["fw-north.exp", "fw-south.wri"]);
        assert_eq!(
            t.map_sources(),
            [
                PathBuf::from("/x/fw-north.exp"),
                PathBuf::from("/x/fw-south.wri"),
                PathBuf::from("/x/new.dc.html"),
            ]
        );
    }

    #[test]
    fn a_scan_closes_the_examples_only() {
        let mut t = ExportTool::default();
        let map = || convert(MAP.as_bytes().to_vec(), unifi::Clients::None).unwrap();
        t.shown = land(&mut t.slots, PathBuf::from("/x/mine.dc.html"), map());
        t.shown = land(&mut t.slots, crate::skills::example_path(1), map());
        assert!(t.example_open());
        let g = t.generation;
        assert!(t.close_examples());
        assert!(t.generation > g, "the map rebuilds");
        assert!(!t.example_open());
        assert_eq!(t.mapnetwork().unwrap().0, &PathBuf::from("/x/mine.dc.html"));
        assert!(!t.close_examples());
    }

    #[test]
    fn read_input_refuses_what_isnt_a_file() {
        let dir = std::env::temp_dir();
        let e = read_input(&dir).err().unwrap();
        assert!(e.ends_with("not a regular file"), "{e}");
        let e = read_input(&dir.join("is-alive-no-such-file"))
            .err()
            .unwrap();
        assert!(e.starts_with("is-alive-no-such-file: "), "{e}");
    }

    /// A config that's there but won't read stays on the site's list (to
    /// try again next visit) until it reads; Clear map forgets it.
    #[test]
    fn a_config_that_wont_read_is_still_remembered() {
        let bad = PathBuf::from("/srv/acme/backup.unf");
        let mut unread = Vec::new();
        note_unread(&mut unread, &bad, false);
        note_unread(&mut unread, &bad, false);
        assert_eq!(unread, std::slice::from_ref(&bad));
        let mut t = ExportTool {
            unread: unread.clone(),
            ..Default::default()
        };
        assert_eq!(t.remembered_paths(), std::slice::from_ref(&bad));
        note_unread(&mut unread, &bad, true);
        assert!(
            unread.is_empty(),
            "read at last: one entry, as an open file"
        );
        t.clear();
        assert!(t.remembered_paths().is_empty());
    }
}
