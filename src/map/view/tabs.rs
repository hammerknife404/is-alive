//! The Map tab with its saved maps: the live map (from the sweep and the
//! files loaded) and maps saved as they were, each a sub-tab in a bar
//! along the bottom. Save, by the zoom controls, keeps the map on show;
//! the bar is hidden until a map is saved or More › Saved maps opens it.

use super::history::Edits;
use super::saved::{self, Purpose, Snapshot};
use super::toolbar::{TabsAsk, TabsMenu};
use super::*;
use std::path::{Path, PathBuf};

/// What Save (by the zoom controls, or Ctrl+S) does for the map on show.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum SaveState {
    /// The live map: Save keeps a copy of it as it is now.
    #[default]
    Live,
    /// A saved map with changes: Save writes them into it.
    Changed,
    /// A saved map as it was saved: nothing to save.
    Saved,
}

/// Another site's saved maps (as found), for Compare › Other sites.
struct OtherSite {
    name: String,
    /// Label ("HQ visit · 2026-10-14"), full name and file of each.
    maps: Vec<(String, String, PathBuf)>,
}

/// How long a listing of other sites' maps is used before it's read again.
const OTHERS_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// One saved map: its file, and its own view (with its own undo).
struct Tab {
    path: PathBuf,
    name: String,
    created: String,
    /// The edits as they are in the file, to tell unsaved changes by.
    saved: Edits,
    view: MapView,
}

/// What a sub-tab's right-click menu asked for.
enum TabEv {
    Rename(usize),
    Update(usize),
    Replace(usize),
    Duplicate(usize),
    Export(usize),
    Delete(usize),
    /// Mark it as found, a plan or a training map.
    Purpose(usize, Purpose),
}

/// What the dialog over the map is asking before it's done.
#[derive(Clone, Copy)]
enum Ask {
    Delete(usize),
    /// Saved map `i` overwritten with the map showing.
    Replace(usize),
}

/// Longest sub-tab label; the full name is in its tooltip.
const LABEL_MAX: usize = 28;

pub struct MapTabs {
    live: MapView,
    saved: Vec<Tab>,
    /// The saved map showing; None for Live.
    shown: Option<usize>,
    /// The bar along the bottom is open.
    bar: bool,
    /// Where saved maps are kept (None: no settings folder).
    dir: Option<PathBuf>,
    /// The sub-tab being renamed, with the name as typed so far.
    renaming: Option<(usize, String)>,
    /// What the dialog open over the map asks about (Delete, Replace).
    asking: Option<Ask>,
    /// Saved maps' files that couldn't be read, and why.
    skipped: Vec<String>,
    /// The Map tab has shown, so `skipped` was told once.
    told: bool,
    /// How card notes are redacted, as every map was last told.
    ov: crate::redact::Overrides,
    /// Other sites' saved maps to compare with, and when they were listed.
    others: Option<(std::time::Instant, Vec<OtherSite>)>,
    /// Save was clicked: done at the start of the next frame.
    save_next: bool,
}

impl MapTabs {
    /// The live map, and the maps saved before (not for the screenshot
    /// tour: its pictures show the map as a new user sees it).
    pub fn new(mode: Option<Mode>) -> Self {
        let tour = std::env::var_os("IS_ALIVE_SHOTS").is_some();
        let dir = saved::folder().filter(|_| !tour);
        let mut live = MapView::new(mode);
        live.note_store = Some(super::notes::Store::open());
        Self::in_dir(live, dir)
    }

    fn in_dir(live: MapView, dir: Option<PathBuf>) -> Self {
        let (found, skipped) = dir.as_deref().map(saved::list).unwrap_or_default();
        let saved: Vec<Tab> = found.into_iter().map(|(p, s)| tab(p, s)).collect();
        Self {
            live,
            bar: !saved.is_empty() || !skipped.is_empty(),
            saved,
            shown: None,
            dir,
            renaming: None,
            asking: None,
            skipped,
            told: false,
            ov: Default::default(),
            save_next: false,
            others: None,
        }
    }

    /// Saved maps that couldn't be read, said once the Map tab shows (and
    /// kept in the bar after).
    fn tell_skipped(&mut self) {
        if self.told {
            return;
        }
        self.told = true;
        let n = self.skipped.len();
        if n > 0 {
            widgets::toast(
                format!(
                    "Couldn't read {n} saved map{}: {}",
                    if n == 1 { "" } else { "s" },
                    self.skipped.join("; ")
                ),
                false,
            );
        }
    }

    /// Once a frame, whichever tab shows: card notes are redacted as the
    /// Notes tab redacts now (every map's, shown or not, as Update writes
    /// one that isn't). When that changes, what's kept is rewritten at
    /// once, as notes.md is: the live map's kept notes, and the notes in
    /// saved maps' files.
    pub fn redact(&mut self, ov: &crate::redact::Overrides) {
        if self.ov != *ov {
            self.ov = ov.clone();
            self.live.ov = ov.clone();
            for t in &mut self.saved {
                t.view.ov = ov.clone();
            }
            for i in 0..self.saved.len() {
                self.redact_file(i);
            }
        }
        self.live.sync_notes();
    }

    /// Saved map `i`'s file with its notes redacted as now, when that
    /// changes any. Only the notes: its unsaved changes stay unsaved.
    fn redact_file(&mut self, i: usize) {
        let t = &self.saved[i];
        let ov = &self.ov;
        let dirty = |n: &String| super::notes::clean(n, ov) != *n;
        if !t.saved.notes.values().any(dirty) {
            return;
        }
        let Ok(mut s) = saved::read(&t.path) else {
            return;
        };
        if !s.edits.notes.values().any(dirty) {
            return;
        }
        for n in s.edits.notes.values_mut() {
            *n = super::notes::clean(n, ov);
        }
        if let Err(e) = saved::write(&t.path, &s) {
            widgets::toast(
                format!("Couldn't redact the notes in \"{}\": {e}", t.name),
                false,
            );
        }
    }

    /// Every card note's text, on every map and kept for the live one:
    /// the Notes tab's keep list holds on to values still in one.
    pub fn note_texts(&self) -> Vec<String> {
        let mut v = self.live.note_texts();
        for t in &self.saved {
            v.extend(t.view.note_texts());
        }
        v
    }

    /// The live map's card notes for the Site Bundle, redacted with `ov`
    /// (the Notes tab's, as of now) and without emoji style marks, as the
    /// Notes part: each card's name, role, address and note, as JSON. None
    /// without any, or when the live map shows an example (its notes are
    /// about no real site).
    pub fn bundle_notes(&self, ov: &crate::redact::Overrides) -> Option<(usize, String)> {
        if matches!(self.live.note_scope, super::notes::Scope::Example(_)) {
            return None;
        }
        let rows: Vec<serde_json::Value> = self
            .live
            .map
            .nodes
            .iter()
            .filter_map(|n| Some((n, self.live.notes.get(&n.id)?)))
            .map(|(n, raw)| {
                serde_json::json!({
                    "card": n.id,
                    "name": n.label,
                    "kind": n.kind,
                    "ip": n.ip.map(|ip| ip.to_string()),
                    "mac": n.mac.as_ref().map(crate::net::mac::fmt),
                    "site": n.site,
                    "inferred": n.inferred(),
                    "note": crate::theme::strip_emoji_styles(&super::notes::clean(raw, ov)),
                })
            })
            .collect();
        (!rows.is_empty()).then(|| {
            (
                rows.len(),
                serde_json::to_string_pretty(&rows).unwrap_or_default(),
            )
        })
    }

    /// The map on screen: Live or a saved one.
    fn view(&mut self) -> &mut MapView {
        match self.shown {
            Some(i) => &mut self.saved[i].view,
            None => &mut self.live,
        }
    }

    /// The map showing on the Map tab (live or saved), for the site
    /// report; `picture` draws it too. None while it's empty.
    pub fn report(&self, src: &Sources, picture: bool) -> Option<crate::report::MapPart> {
        match self.shown {
            Some(i) => {
                let t = self.saved.get(i)?;
                let mut part = t
                    .view
                    .report(src, format!("Saved map “{}”", t.name), picture)?;
                part.stamp = std::fs::read(&t.path)
                    .ok()
                    .map(|bytes| crate::report::stamp(&t.path, &bytes));
                Some(part)
            }
            None => {
                let mut part = self.live.report(src, "Live map".into(), picture)?;
                // Built from a /mapnetwork map: which file, and which version.
                part.stamp = src
                    .export
                    .mapnetwork()
                    .map(|(path, doc)| crate::report::stamp(path, doc.html.as_bytes()));
                Some(part)
            }
        }
    }

    /// The Map tab shows the live map, not a saved one.
    pub fn showing_live(&self) -> bool {
        self.shown.is_none()
    }

    /// Changes when what the report would take from the map showing does.
    pub fn report_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.shown.hash(&mut h);
        match self.shown.and_then(|i| self.saved.get(i)) {
            Some(t) => t.view.report_key(&mut h),
            None => self.live.report_key(&mut h),
        }
        h.finish()
    }

    /// Rebuild the live map from the data on the next frame (Reload).
    pub fn reload(&mut self) {
        self.live.reload();
    }

    /// What a finished sweep found is on the live map (not left off it as
    /// another network's).
    pub fn shows_sweep(&self, src: &Sources) -> bool {
        self.live.shows_sweep(src)
    }

    /// The addresses of the live map's cards, built from the data here and
    /// now (the map itself rebuilds only while it's on screen) with its
    /// collapsed sites: where `find` would land. What On map in Sweep and
    /// Results checks before it offers itself. Reads only.
    pub fn live_ips(&self, src: &Sources) -> HashSet<std::net::Ipv4Addr> {
        let input = self.live.input(src);
        if input.is_empty() {
            return HashSet::new();
        }
        let mut map = crate::map::build(&input);
        map.close_sites(&self.live.closed);
        map.nodes.iter().filter_map(|n| n.ip).collect()
    }

    /// Keep every map's card runs going while another tab is shown.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.live.poll(ctx);
        for t in &mut self.saved {
            t.view.poll(ctx);
        }
    }

    /// For the screenshot tour: a card selected on the map showing.
    pub fn select_for_shots(&mut self) {
        self.view().select_for_shots();
    }

    /// For the screenshot tour: the map in Zones with its access points' box
    /// selected. False until the Zones layout is in (a frame later).
    pub fn zones_for_shots(&mut self) -> bool {
        self.view().zones_for_shots()
    }

    /// For the screenshot tour: the map opened up into the exploded view,
    /// split this far (None: flat again). False until it has settled.
    pub fn explode_for_shots(&mut self, split: Option<f32>, three_d: bool) -> bool {
        self.view().explode_for_shots(split, three_d)
    }

    /// For the performance probe: packets flowing (as if just touched) or
    /// held still (as if left alone), and the 3D view spinning or not.
    pub fn flow_for_perf(&mut self, flowing: bool, spin: bool, now: f64) {
        self.view().flow_for_perf(flowing, spin, now);
    }

    /// Cards on the map showing.
    pub fn cards(&self) -> usize {
        match self.shown {
            Some(i) => self.saved[i].view.cards(),
            None => self.live.cards(),
        }
    }

    /// For the screenshot tour: back to the map's own layout.
    pub fn default_layout_for_shots(&mut self) {
        self.view().default_layout_for_shots();
    }

    /// A saved map handed over by Config Export (opened or dropped): kept
    /// with the others and shown. Why not, when it couldn't be.
    pub fn open_file(&mut self, path: &Path, data: &[u8]) -> Result<(), String> {
        let name = crate::tools::export::file_name(path);
        // One of this site's own saved maps: show its tab, not a copy of
        // it as "Name (2)" (Open… starts in the maps folder).
        let same = |p: &Path| match (p.canonicalize(), path.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => p == path,
        };
        if let Some(k) = self.saved.iter().position(|t| same(&t.path)) {
            self.shown = Some(k);
            self.bar = true;
            widgets::toast(format!("{name} is already open"), true);
            return Ok(());
        }
        let r = saved::parse(data).and_then(|s| self.add(s, &name));
        if let Err(e) = &r {
            widgets::toast(format!("Couldn't open {name}: {e}"), false);
        }
        r
    }

    /// Keep a map read from a file as a new saved map, and show it. It
    /// keeps the date it was first saved (a colleague's map from last month
    /// isn't today's visit in Compare); one without a date is dated now.
    fn add(&mut self, mut s: Snapshot, from: &str) -> Result<(), String> {
        if chrono::DateTime::parse_from_rfc3339(&s.created).is_err() {
            s.created = saved::now();
        }
        let day = super::since::day(&s.created);
        self.keep_new(s)?;
        widgets::toast(format!("Opened {from} as a saved map (saved {day})"), true);
        Ok(())
    }

    /// Write `s` as a new saved map, add its sub-tab and show it. A name
    /// another saved map has gets a number: "Acme (2)".
    fn keep_new(&mut self, mut s: Snapshot) -> Result<(), String> {
        let Some(dir) = &self.dir else {
            return Err("no settings folder to keep saved maps in".into());
        };
        s.name = self.unique_name(&s.name, None);
        // A file opened from elsewhere: its notes redacted as here.
        for n in s.edits.notes.values_mut() {
            *n = super::notes::clean(n, &self.ov);
        }
        let path = saved::fresh_path(dir, &s.name);
        saved::write(&path, &s).map_err(|e| format!("couldn't save the map: {e}"))?;
        self.saved.push(tab(path, s));
        if let Some(t) = self.saved.last_mut() {
            t.view.ov = self.ov.clone();
        }
        self.shown = Some(self.saved.len() - 1);
        self.bar = true;
        Ok(())
    }

    /// `name`, or with a number if another saved map (not `skip`) has it.
    fn unique_name(&self, name: &str, skip: Option<usize>) -> String {
        let taken = |n: &str| {
            self.saved
                .iter()
                .enumerate()
                .any(|(k, t)| Some(k) != skip && t.name == n)
        };
        (1..)
            .map(|k| match k {
                1 => name.to_string(),
                k => format!("{name} ({k})"),
            })
            .find(|n| !taken(n))
            .unwrap_or_else(|| name.to_string())
    }

    /// The map showing, as a saved map called `name`. None when it's
    /// empty.
    fn snapshot_shown(&self, src: &Sources, name: &str, created: String) -> Option<Snapshot> {
        match self.shown {
            Some(i) => {
                let v = &self.saved[i].view;
                let full = saved::copy_map(v.frozen.as_deref()?);
                Some(v.snapshot(name, created, full))
            }
            None => {
                let v = &self.live;
                if v.map.nodes.is_empty() {
                    return None;
                }
                // Built again with every site open: collapsed ones open
                // again from the saved map.
                let full = crate::map::build(&v.input(src));
                let mut s = v.snapshot(name, created, full);
                // The blank example is a start to fill in: a plan, not
                // what was found.
                if src
                    .export
                    .mapnetwork()
                    .is_some_and(|(p, _)| crate::skills::is_blank(p))
                {
                    s.purpose = Purpose::Plan;
                }
                Some(s)
            }
        }
    }

    /// The name a map gets when saved: the saved map's own, or the date.
    /// What Save does for the map on show.
    fn save_state(&self) -> SaveState {
        match self.shown {
            None => SaveState::Live,
            Some(i) if self.saved[i].view.edits_differ(&self.saved[i].saved) => SaveState::Changed,
            Some(_) => SaveState::Saved,
        }
    }

    /// Save (by the zoom controls) or Ctrl+S: the live map is kept as a new
    /// saved map, named with the date and time, ready to be renamed in the
    /// bar, and Live stays on show; a saved map gets its changes written.
    fn save(&mut self, src: &Sources) {
        match (self.save_state(), self.shown) {
            (SaveState::Changed, Some(i)) => {
                self.update(i);
            }
            (SaveState::Saved, _) => widgets::toast("Already saved: nothing has changed", true),
            _ => {
                let name = self.default_name();
                let Some(s) = self.snapshot_shown(src, &name, saved::now()) else {
                    widgets::toast(NOTHING_YET, false);
                    return;
                };
                match self.keep_new(s) {
                    Ok(()) => {
                        // Still the live map on show: it goes on updating.
                        self.shown = None;
                        let i = self.saved.len() - 1;
                        widgets::toast(
                            format!(
                                "Saved \"{}\" with this site's saved maps, along the bottom",
                                self.saved[i].name
                            ),
                            true,
                        );
                        self.renaming = Some((i, self.saved[i].name.clone()));
                    }
                    Err(e) => widgets::toast(format!("Couldn't save the map: {e}"), false),
                }
            }
        }
    }

    fn default_name(&self) -> String {
        match self.shown {
            Some(i) => format!("{} copy", self.saved[i].name),
            None => format!("Map {}", chrono::Local::now().format("%Y-%m-%d %H:%M")),
        }
    }

    /// Map → Clear map, once the files and the sweep are cleared: the live
    /// map starts over (cards, pins, moves, undo), as on a fresh start.
    /// What's the user's, not the network's, carries over: the layout,
    /// Clients, Links, Trace to WAN, the roles faded out, Layers and the
    /// legend, how notes are redacted, and the card notes kept on this
    /// computer.
    pub fn clear_live(&mut self) {
        let old = std::mem::replace(&mut self.live, MapView::new(None));
        self.live.mode = old.mode;
        self.live.clients = old.clients;
        self.live.links = old.links;
        self.live.lay.links = old.links;
        self.live.trace_wan = old.trace_wan;
        self.live.hidden = old.hidden;
        self.live.side = old.side;
        self.live.legend = old.legend;
        self.live.ov = old.ov;
        self.live.note_store = old.note_store;
        self.shown = None;
    }

    /// Another site opened: its saved maps and kept card notes. The live
    /// map starts over (as Clear map leaves it) unless `keep_live`: a new
    /// site made from what's open takes it along.
    pub fn switch_site(&mut self, keep_live: bool) {
        if !keep_live {
            self.clear_live();
        }
        let tour = std::env::var_os("IS_ALIVE_SHOTS").is_some();
        let mut live = std::mem::replace(&mut self.live, MapView::new(None));
        live.note_store = Some(super::notes::Store::open());
        // Written to the new site's store next frame, carried or not.
        live.note_synced = Default::default();
        // The last site's redaction (its allow list, its configs' secrets)
        // isn't this one's: the Notes tab sends this site's next frame.
        live.ov = Default::default();
        // The saved map it was compared with is another site's.
        live.since = None;
        *self = Self::in_dir(live, saved::folder().filter(|_| !tour));
    }

    /// Saved maps with changes not written to their files, by name.
    pub fn unsaved(&self) -> Vec<String> {
        self.saved
            .iter()
            .filter(|t| t.view.edits_differ(&t.saved))
            .map(|t| t.name.clone())
            .collect()
    }

    /// The live map's cards with a MAC Wake can use, by name (Ping's Wake).
    pub fn wakeable(&self) -> Vec<crate::tools::ping::Known> {
        self.live.wakeable()
    }

    /// Show the live map with the card at `ip` selected (from another
    /// tab's inspector): next time the Map is drawn.
    pub fn find(&mut self, ip: std::net::Ipv4Addr) {
        self.shown = None;
        self.live.pick_ip = Some(ip);
    }

    pub fn ui(&mut self, ui: &mut Ui, src: Sources) -> Option<Action> {
        self.tell_skipped();
        self.redact(src.redact);
        // Save (by the zoom controls) last frame, or Ctrl+S on the Map now
        // (Notes has its own).
        let key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        if std::mem::take(&mut self.save_next) || key {
            self.save(&src);
        }
        let state = self.save_state();
        let mut open = false;
        if self.bar {
            open = egui::Panel::bottom("map_saved_bar")
                .resizable(false)
                .show(ui, |ui| self.bar_ui(ui, &src))
                .inner;
        }
        self.confirm_dialog(ui.ctx(), &src);
        let bar = self.bar;
        let saved = self.shown.is_some();
        let menu = self.tabs_menu(&src);
        let view = self.view();
        view.bar = bar;
        view.tabs_menu = menu;
        view.save_state = state;
        let act = view.ui(ui, src);
        let save = std::mem::take(&mut view.save_asked);
        let flip = std::mem::take(&mut view.bar_flip);
        let ask = view.tabs_ask.take();
        let empty = view.map.nodes.is_empty();
        // Done next frame, before the map is drawn: Sources went to the view.
        if save {
            self.save_next = true;
            ui.ctx().request_repaint();
        }
        if flip {
            self.bar = !self.bar;
        }
        match ask {
            Some(TabsAsk::CloseSaved) => self.shown = None,
            Some(TabsAsk::DeleteSaved) => {
                if let Some(i) = self.shown {
                    self.asking = Some(Ask::Delete(i));
                }
            }
            Some(TabsAsk::Compare(n)) => {
                if let Some(&j) = self.compare_found().get(n) {
                    self.compare_with(j);
                }
            }
            Some(TabsAsk::ListOthers) => self.list_others(),
            Some(TabsAsk::CompareOther(s, m)) => self.compare_other(s, m),
            Some(TabsAsk::StopCompare) => self.live.since = None,
            Some(TabsAsk::Clear) => return Some(Action::ClearLive),
            None => {}
        }
        // Nothing mapped, so no canvas (or Save): a link to the bar instead.
        if empty && !self.bar && !self.saved.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(10.0);
                if ui.link("Show the saved maps").clicked() {
                    self.bar = true;
                }
            });
        }
        // The bar's Open… is the toolbar's: one dialog, every kind of file.
        let act = act.or(open.then_some(Action::Open));
        match act {
            // Scanning, reloading and examples are the live map's. (Files
            // opened go to Live once they're read: see `show_live`.)
            Some(Action::Sweep | Action::Reload | Action::Example(_) | Action::CloseExample)
                if saved =>
            {
                self.shown = None;
                act
            }
            // A saved map's layout isn't the one new maps start with.
            Some(Action::Layout(_)) if saved => None,
            act => act,
        }
    }

    /// Files the user opened are in (Open…, a drop, Open with): a saved map
    /// on show gives way to the live map, which has them. True if it did.
    pub fn show_live(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// What the toolbar shows for the saved maps: the one on show, Compare's
    /// list, and whether Clear map has anything to clear.
    fn tabs_menu(&self, src: &Sources) -> TabsMenu {
        let live = &self.live;
        let example = matches!(
            live.note_scope,
            super::notes::Scope::Example(_) | super::notes::Scope::Blank
        );
        let compare = self
            .compare_found()
            .into_iter()
            .map(|j| {
                let t = &self.saved[j];
                let on = live
                    .since
                    .as_ref()
                    .is_some_and(|s| s.name == t.name && s.created == t.created);
                (
                    format!("{} · {}", short(&t.name), super::since::day(&t.created)),
                    t.name.clone(),
                    on,
                )
            })
            .collect();
        let (others, others_stale) = match &self.others {
            Some((at, list)) => (
                list.iter()
                    .map(|o| {
                        let maps = o.maps.iter().map(|(l, n, _)| (l.clone(), n.clone()));
                        (o.name.clone(), maps.collect())
                    })
                    .collect(),
                at.elapsed() > OTHERS_FOR,
            ),
            None => (Vec::new(), true),
        };
        TabsMenu {
            others,
            others_stale,
            saved: self.shown.map(|i| self.saved[i].name.clone()),
            can_compare: self.shown.is_none() && !live.map.nodes.is_empty() && !example,
            compare,
            comparing: live.since.is_some(),
            clearable: src.export.has_files()
                || src.sweep.is_running()
                || src.sweep.finished().is_some(),
        }
    }

    /// The saved maps the live map can be compared with: as found (a plan
    /// or a training map is no visit), newest first.
    fn compare_found(&self) -> Vec<usize> {
        let mut found: Vec<usize> = (0..self.saved.len())
            .filter(|&j| self.saved[j].view.purpose == Purpose::AsFound)
            .collect();
        found.sort_by(|&a, &b| self.saved[b].created.cmp(&self.saved[a].created));
        found
    }

    /// Every other site with saved maps as found, most recently opened
    /// first, and its maps newest first.
    fn list_others(&mut self) {
        let here = crate::site::current();
        let list = crate::site::list()
            .into_iter()
            .filter(|s| s.folder != here && s.maps > 0)
            .filter_map(|s| {
                let found = saved::list_summaries(&s.path.join("maps"));
                let mut maps: Vec<(String, String, PathBuf)> = found
                    .into_iter()
                    .filter(|(_, m)| m.purpose == Purpose::AsFound)
                    .map(|(p, m)| {
                        let label =
                            format!("{} · {}", short(&m.name), super::since::day(&m.created));
                        (label, m.name, p)
                    })
                    .collect();
                maps.reverse();
                (!maps.is_empty()).then_some(OtherSite { name: s.name, maps })
            })
            .collect();
        self.others = Some((std::time::Instant::now(), list));
    }

    /// Compare the live map with another site's saved map, read from its
    /// file now (it may have changed since it was listed).
    fn compare_other(&mut self, site: usize, map: usize) {
        let Some((_, list)) = &self.others else {
            return;
        };
        let Some(o) = list.get(site) else { return };
        let Some((_, _, path)) = o.maps.get(map) else {
            return;
        };
        let site_name = o.name.clone();
        match saved::read(path) {
            Ok(s) => {
                let was_all = s.edits.clients == Clients::All;
                let name = format!("{} ({site_name})", s.name);
                let since = super::since::Since::new(name, s.created, s.map, was_all);
                self.live.compare_with(since);
            }
            Err(e) => widgets::toast(format!("Couldn't read that map: {e}"), false),
        }
    }

    /// Compare the live map with saved map `j`.
    fn compare_with(&mut self, j: usize) {
        let t = &self.saved[j];
        let was = saved::copy_map(t.view.frozen.as_deref().unwrap_or(&t.view.map));
        let was_all = t.saved.clients == Clients::All;
        let s = super::since::Since::new(t.name.clone(), t.created.clone(), was, was_all);
        self.live.compare_with(s);
    }

    /// Live, a sub-tab for each saved map, and Open files…; true when it
    /// was clicked. (Save is by the zoom controls.)
    fn bar_ui(&mut self, ui: &mut Ui, src: &Sources) -> bool {
        let mut ev = None;
        let mut open = false;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("×")
                    .on_hover_text("Hide this bar (More › Saved maps opens it again)")
                    .clicked()
                {
                    self.bar = false;
                }
                open = ui
                    .add_enabled(!src.export.picking(), egui::Button::new("Open files…"))
                    .on_hover_text(
                        "Open a saved map's .json (someone else's too: it keeps its date), or a \
                         backup, export or /mapnetwork map for the live map",
                    )
                    .on_disabled_hover_text("The file dialog is open")
                    .clicked();
                self.skipped_note(ui);
                ui.separator();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    // The wheel scrolls the tabs sideways, and the bar
                    // takes room of its own rather than covering them.
                    ui.style_mut().always_scroll_the_only_direction = true;
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    egui::ScrollArea::horizontal()
                        .id_salt("map_saved_tabs")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| ev = self.tabs_row(ui));
                        });
                });
            });
        });
        match ev {
            Some(TabEv::Rename(i)) => self.renaming = Some((i, self.saved[i].name.clone())),
            Some(TabEv::Update(i)) => {
                self.update(i);
            }
            Some(TabEv::Replace(i)) => self.asking = Some(Ask::Replace(i)),
            Some(TabEv::Duplicate(i)) => {
                let t = &self.saved[i];
                let name = format!("{} copy", t.name);
                let full = t.view.frozen.as_deref().map(saved::copy_map);
                if let Some(full) = full {
                    let s = t.view.snapshot(&name, saved::now(), full);
                    if let Err(e) = self.keep_new(s) {
                        widgets::toast(format!("Couldn't copy the map: {e}"), false);
                    }
                }
            }
            Some(TabEv::Export(i)) => {
                let t = &self.saved[i];
                if let Some(full) = t.view.frozen.as_deref().map(saved::copy_map) {
                    let s = t.view.snapshot(&t.name, t.created.clone(), full);
                    widgets::save_file(
                        format!("{}.json", saved::slug(&t.name)),
                        "is-alive map",
                        vec!["json"],
                        saved::to_json(&s),
                    );
                }
            }
            Some(TabEv::Delete(i)) => self.asking = Some(Ask::Delete(i)),
            Some(TabEv::Purpose(i, p)) => self.set_purpose(i, p),
            None => {}
        }
        open
    }

    /// Saved maps' files that couldn't be read: how many, and why on
    /// hover.
    fn skipped_note(&self, ui: &mut Ui) {
        let n = self.skipped.len();
        if n == 0 {
            return;
        }
        ui.label(RichText::new(format!("⚠ {n} couldn't be read")).color(widgets::warn()))
            .on_hover_text(format!(
                "These files in {} aren't saved maps this version can open:\n{}",
                self.dir
                    .as_deref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default(),
                self.skipped.join("\n")
            ));
    }

    /// The sub-tabs; what one's menu asked for.
    fn tabs_row(&mut self, ui: &mut Ui) -> Option<TabEv> {
        let mut ev = None;
        ui.weak("Maps");
        if ui
            .selectable_label(self.shown.is_none(), "Live")
            .on_hover_text("The map from the sweep and the files loaded now")
            .clicked()
        {
            self.shown = None;
        }
        for i in 0..self.saved.len() {
            if self.renaming.as_ref().is_some_and(|r| r.0 == i) {
                self.rename_box(ui);
                continue;
            }
            let t = &self.saved[i];
            let changed = t.view.edits_differ(&t.saved);
            let (purpose, faults) = (t.view.purpose, t.view.faults.len());
            let what = if changed {
                "Changed since it was saved: right-click › Update with current keeps the changes"
            } else {
                "A saved map. Right-click to mark what it is, rename, update, duplicate, export \
                 or delete it"
            };
            let note = purpose_note(purpose, faults)
                .map(|n| format!("{n}\n"))
                .unwrap_or_default();
            let tip = format!(
                "{}\n{note}{what}\n{} · saved {}",
                t.name,
                crate::tools::export::file_name(&t.path),
                t.created.get(..10).unwrap_or(&t.created)
            );
            let label = tab_text(ui, &t.name, purpose, changed);
            let r = ui
                .selectable_label(self.shown == Some(i), label)
                .on_hover_text(tip);
            if r.clicked() {
                self.shown = Some(i);
            }
            r.context_menu(|ui| {
                ev = tab_menu(ui, i, self.shown, changed, purpose, faults);
            });
        }
        if self.saved.is_empty() {
            ui.weak("Save the map as it is now to come back to it later");
        }
        ev
    }

    /// The name box in place of a sub-tab: Enter or a click away keeps
    /// the name, Esc doesn't.
    fn rename_box(&mut self, ui: &mut Ui) {
        let Some((i, name)) = &mut self.renaming else {
            return;
        };
        let i = *i;
        let r = widgets::line(ui, crate::input::Field::Text, name, 160.0, "Map name");
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        if r.lost_focus() {
            let keep = !ui.input(|k| k.key_pressed(egui::Key::Escape));
            let name = crate::input::line(name, saved::NAME_MAX);
            self.renaming = None;
            if keep && !name.is_empty() && name != self.saved[i].name {
                let name = self.unique_name(&name, Some(i));
                self.rename(i, name);
            }
        }
    }

    /// Saved map `i` as its file has it (unsaved changes left out); what's
    /// showing if the file went.
    fn on_file(&self, i: usize) -> Option<Snapshot> {
        let t = &self.saved[i];
        match saved::read(&t.path) {
            Ok(s) => Some(s),
            Err(_) => t.view.frozen.as_deref().map(|full| {
                t.view
                    .snapshot(&t.name, t.created.clone(), saved::copy_map(full))
            }),
        }
    }

    /// Rename a saved map: its file takes the new name too. What's in the
    /// file stays as it was (unsaved changes aren't written).
    fn rename(&mut self, i: usize, name: String) {
        let Some(dir) = self.dir.clone() else { return };
        let Some(mut s) = self.on_file(i) else { return };
        let t = &self.saved[i];
        s.name = name.clone();
        let path = if saved::slug(&name) == saved::slug(&t.name) {
            t.path.clone()
        } else {
            saved::fresh_path(&dir, &name)
        };
        match saved::write(&path, &s) {
            Ok(()) => {
                let t = &mut self.saved[i];
                if path != t.path {
                    let _ = std::fs::remove_file(&t.path);
                }
                t.path = path;
                t.name = name;
            }
            Err(e) => widgets::toast(format!("Couldn't rename the map: {e}"), false),
        }
    }

    /// Mark saved map `i` as found, a plan or a training map, in its file
    /// at once (not a step to undo: it's what the map is, not a change to
    /// it). Unsaved changes stay unsaved. A map with an answer key stays a
    /// training map.
    fn set_purpose(&mut self, i: usize, p: Purpose) {
        let t = &self.saved[i];
        if t.view.purpose == p || (p != Purpose::Training && !t.view.faults.is_empty()) {
            return;
        }
        let Some(mut s) = self.on_file(i) else { return };
        s.purpose = p;
        if let Err(e) = saved::write(&t.path, &s) {
            widgets::toast(format!("Couldn't save the map: {e}"), false);
            return;
        }
        let t = &mut self.saved[i];
        t.view.purpose = p;
        let what = match p {
            Purpose::AsFound => "as found",
            Purpose::Plan => "a plan",
            Purpose::Training => "a training map",
        };
        widgets::toast(format!("\"{}\" is now marked {what}", t.name), true);
    }

    /// Update with current: saved map `i` keeps the changes made to it
    /// since it was saved, shown or not. Its view (and its undo) carries
    /// on. False if its file couldn't be written (said in a toast).
    fn update(&mut self, i: usize) -> bool {
        let t = &self.saved[i];
        let Some(full) = t.view.frozen.as_deref().map(saved::copy_map) else {
            return true;
        };
        let s = t.view.snapshot(&t.name, t.created.clone(), full);
        if let Err(e) = saved::write(&t.path, &s) {
            widgets::toast(format!("Couldn't save \"{}\": {e}", t.name), false);
            return false;
        }
        let t = &mut self.saved[i];
        // As the view has them (its notes as typed; the file's redacted).
        t.saved = t.view.edits();
        widgets::toast(format!("Updated \"{}\"", t.name), true);
        true
    }

    /// Update every saved map with changes not written (closing the
    /// window): the names of those that couldn't be, which then show.
    pub fn update_all(&mut self) -> Vec<String> {
        let mut failed = Vec::new();
        for i in 0..self.saved.len() {
            if self.saved[i].view.edits_differ(&self.saved[i].saved) && !self.update(i) {
                failed.push(self.saved[i].name.clone());
                self.shown = Some(i);
            }
        }
        failed
    }

    /// Replace with the map showing (asked first): saved map `i` becomes
    /// Live's map or another saved one, its own map and undo gone.
    fn replace(&mut self, i: usize, src: &Sources) {
        let (name, created) = (self.saved[i].name.clone(), self.saved[i].created.clone());
        let Some(s) = self.snapshot_shown(src, &name, created) else {
            widgets::toast("Nothing on the map to save", false);
            return;
        };
        if let Err(e) = saved::write(&self.saved[i].path, &s) {
            widgets::toast(format!("Couldn't save the map: {e}"), false);
            return;
        }
        let path = self.saved[i].path.clone();
        self.saved[i] = tab(path, s);
        self.saved[i].view.ov = self.ov.clone();
        widgets::toast(format!("Replaced \"{name}\""), true);
    }

    /// Delete… and Replace…: ask first, then do it.
    fn confirm_dialog(&mut self, ctx: &egui::Context, src: &Sources) {
        let Some(ask) = self.asking else { return };
        let (Ask::Delete(i) | Ask::Replace(i)) = ask;
        if i >= self.saved.len() {
            self.asking = None;
            return;
        }
        let t = &self.saved[i];
        let (title, body, verb) = match ask {
            Ask::Delete(_) => (
                format!("Delete \"{}\"?", t.name),
                "Its file is deleted too. This can't be undone.".to_string(),
                "Delete",
            ),
            Ask::Replace(_) => (
                format!("Replace \"{}\" with the map showing?", t.name),
                format!(
                    "Its file then holds {} instead{}. This can't be undone.",
                    match self.shown {
                        Some(k) => format!("\"{}\"", self.saved[k].name),
                        None => "the live map".into(),
                    },
                    if t.view.edits_differ(&t.saved) {
                        ", and its own unsaved changes are lost"
                    } else {
                        ""
                    }
                ),
                "Replace",
            ),
        };
        let mut yes = false;
        let r = egui::Modal::new(egui::Id::new("map_confirm")).show(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.strong(title);
            ui.label(body);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new(verb).color(widgets::bad()))
                    .clicked()
                {
                    yes = true;
                    ui.close();
                }
                if ui.button("Cancel").clicked() {
                    ui.close();
                }
            });
        });
        if yes {
            match ask {
                Ask::Delete(i) => self.delete(i),
                Ask::Replace(i) => self.replace(i, src),
            }
        }
        if r.should_close() {
            self.asking = None;
        }
    }

    fn delete(&mut self, i: usize) {
        let t = self.saved.remove(i);
        if let Err(e) = std::fs::remove_file(&t.path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            widgets::toast(format!("Couldn't delete the map's file: {e}"), false);
        }
        self.shown = match self.shown {
            Some(k) if k == i => None,
            Some(k) if k > i => Some(k - 1),
            k => k,
        };
        self.renaming = None;
        self.asking = None;
        widgets::toast(format!("Deleted \"{}\"", t.name), true);
    }
}

/// A saved map's sub-tab, from the map as read or written.
fn tab(path: PathBuf, s: Snapshot) -> Tab {
    Tab {
        path,
        name: s.name.clone(),
        created: s.created.clone(),
        saved: s.edits.clone(),
        view: MapView::from_saved(s),
    }
}

/// A name cut to fit a sub-tab.
fn short(name: &str) -> String {
    if name.chars().count() <= LABEL_MAX {
        return name.to_string();
    }
    let cut: String = name.chars().take(LABEL_MAX - 1).collect();
    format!("{}…", cut.trim_end())
}

/// What a sub-tab's tooltip says a plan or a training map is. Of the
/// answer key, only how many faults: never what they are.
fn purpose_note(p: Purpose, faults: usize) -> Option<String> {
    let mut s = p.caption()?.to_string();
    if faults > 0 {
        s += &format!(
            "\nAnswer key: {faults} fault{}, hidden",
            if faults == 1 { "" } else { "s" }
        );
    }
    Some(s)
}

/// A sub-tab's label: its name cut to fit, a small tag for a plan or a
/// training map, and • when it has changes not saved.
fn tab_text(ui: &Ui, name: &str, p: Purpose, changed: bool) -> egui::WidgetText {
    let dot = if changed { " •" } else { "" };
    let Some(tag) = p.tag() else {
        return format!("{}{dot}", short(name)).into();
    };
    let mut job = egui::text::LayoutJob::default();
    let mut add = |t: RichText| {
        t.append_to(
            &mut job,
            ui.style(),
            egui::FontSelection::Default,
            egui::Align::Center,
        )
    };
    add(RichText::new(short(name)));
    add(RichText::new(format!(" {}", tag.to_uppercase()))
        .small()
        .strong()
        .color(widgets::warn()));
    if changed {
        add(RichText::new(dot));
    }
    job.into()
}

/// A sub-tab's right-click menu. `changed`: it has changes not saved.
/// `faults`: how many in its answer key.
fn tab_menu(
    ui: &mut Ui,
    i: usize,
    shown: Option<usize>,
    changed: bool,
    purpose: Purpose,
    faults: usize,
) -> Option<TabEv> {
    let mut ev = None;
    ui.menu_button(format!("What it is: {}", purpose.name()), |ui| {
        for p in Purpose::ALL {
            let tip = match p {
                Purpose::AsFound => "Found on a network: a sweep, backups, a /mapnetwork map",
                Purpose::Plan => "Drawn by hand: a network to build or change, not discovered",
                Purpose::Training => "Made up for practice, not discovered",
            };
            // An answer key makes it a training map.
            let on = p == Purpose::Training || faults == 0;
            if ui
                .add_enabled(on, egui::Button::selectable(p == purpose, p.name()))
                .on_hover_text(tip)
                .on_disabled_hover_text(format!(
                    "It has a training answer key ({faults} fault{}, hidden): it stays a \
                     training map",
                    if faults == 1 { "" } else { "s" }
                ))
                .clicked()
            {
                if p != purpose {
                    ev = Some(TabEv::Purpose(i, p));
                }
                ui.close();
            }
        }
    });
    ui.separator();
    let mut item = |ui: &mut Ui, on: bool, label: &str, tip: &str, e: TabEv| {
        if ui
            .add_enabled(on, egui::Button::new(label))
            .on_hover_text(tip)
            .on_disabled_hover_text("No changes since it was saved")
            .clicked()
        {
            ev = Some(e);
            ui.close();
        }
    };
    item(
        ui,
        true,
        "Rename…",
        "Give it another name",
        TabEv::Rename(i),
    );
    item(
        ui,
        changed,
        "Update with current",
        "Keep the changes made to it since it was saved (marked •)",
        TabEv::Update(i),
    );
    // Only from another map: on its own tab it would replace itself.
    if shown != Some(i) {
        let tip = match shown {
            Some(_) => "Overwrite it with the saved map showing now (asks first)",
            None => "Overwrite it with the live map as it is now (asks first)",
        };
        item(
            ui,
            true,
            "Replace with the map showing…",
            tip,
            TabEv::Replace(i),
        );
    }
    item(
        ui,
        true,
        "Duplicate",
        "A copy of it, as it is now, beside it",
        TabEv::Duplicate(i),
    );
    item(
        ui,
        true,
        "Save JSON…",
        "Save it as a file to share: Open files… (in this bar, More › Open… or Config Export) \
         reads it, with its date",
        TabEv::Export(i),
    );
    ui.separator();
    item(
        ui,
        true,
        "Delete…",
        "Take it and its file away (asks first)",
        TabEv::Delete(i),
    );
    ev
}

/// How wide Save is on the canvas.
const TOGGLE_W: f32 = 56.0;
/// How tall Save and the zoom controls are.
const CORNER_H: f32 = crate::theme::TARGET_H;

/// Which zoom controls the canvas's bottom right corner has room for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ZoomRow {
    /// Centre and the % (the keys still do both).
    pub all: bool,
    /// − and +.
    pub plus_minus: bool,
    /// The row's width, its buttons and the gaps between them.
    pub w: f32,
}

/// The zoom controls on a canvas `w` wide: all of them (−, %, +, Centre,
/// Fit) when Save fits beside them; else without Centre and the %, so
/// Save keeps its place beside the row; Fit alone on the narrowest.
pub(super) fn zoom_row(w: f32) -> ZoomRow {
    const FULL: f32 = 28.0 + 54.0 + 28.0 + 66.0 + 40.0 + 4.0 * 4.0;
    const SHORT: f32 = 28.0 + 28.0 + 40.0 + 2.0 * 4.0;
    let beside = |row: f32| w - 10.0 - row - 12.0 - TOGGLE_W >= 8.0;
    if beside(FULL) {
        ZoomRow {
            all: true,
            plus_minus: true,
            w: FULL,
        }
    } else if w - 20.0 >= SHORT {
        ZoomRow {
            all: false,
            plus_minus: true,
            w: SHORT,
        }
    } else {
        ZoomRow {
            all: false,
            plus_minus: false,
            w: 40.0,
        }
    }
}

/// The zoom controls' room from the right edge of a canvas `w` wide, and
/// the gap before Save.
fn zoom_w(w: f32) -> f32 {
    10.0 + zoom_row(w).w + 12.0
}

/// Where Save goes: left of the zoom controls, or above them on a canvas
/// too narrow for both in a row. None with no room at all (Ctrl+S still
/// saves).
pub(super) fn toggle_rect(rect: Rect) -> Option<Rect> {
    let right = rect.max.x - zoom_w(rect.width());
    if right - TOGGLE_W >= rect.min.x + 8.0 {
        return Some(Rect::from_min_max(
            pos2(right - TOGGLE_W, rect.max.y - 10.0 - CORNER_H),
            pos2(right, rect.max.y - 10.0),
        ));
    }
    let r = Rect::from_min_max(
        pos2(
            rect.max.x - 10.0 - TOGGLE_W,
            rect.max.y - 16.0 - 2.0 * CORNER_H,
        ),
        pos2(rect.max.x - 10.0, rect.max.y - 16.0 - CORNER_H),
    );
    (r.min.x >= rect.min.x + 8.0 && r.min.y >= rect.min.y + 40.0).then_some(r)
}

/// Where the controls along the canvas's bottom edge start: the legend
/// stops short of it.
pub fn corner_left(rect: Rect) -> f32 {
    match toggle_rect(rect) {
        Some(r) if r.max.y > rect.max.y - 30.0 => r.min.x,
        _ => rect.max.x - zoom_w(rect.width()) + 12.0,
    }
}

/// Where the controls in the canvas's bottom right corner start from the
/// top: the zoom controls, or Save when it sits above them. A legend
/// laid out above them stops short of it.
pub fn corner_top(rect: Rect) -> f32 {
    let zoom = rect.max.y - 10.0 - CORNER_H;
    match toggle_rect(rect) {
        Some(r) if r.max.y <= rect.max.y - 30.0 => r.min.y.min(zoom),
        _ => zoom,
    }
}

impl MapView {
    /// Save, beside the zoom controls in the canvas corner: keeps the map
    /// on show (see `MapTabs::save`).
    pub(super) fn save_button(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(r) = toggle_rect(rect) else { return };
        let (on, tip) = match self.save_state {
            SaveState::Live => (
                true,
                "Keep this map as it is now, with your moves, pins, folds and notes, to come \
                 back to or compare with on the next visit. It goes in the saved maps along \
                 the bottom (Ctrl+S)",
            ),
            SaveState::Changed => (true, "Save your changes to this saved map (Ctrl+S)"),
            SaveState::Saved => (false, ""),
        };
        let button = egui::Button::new("Save")
            .corner_radius(crate::theme::R_CONTROL)
            .min_size(r.size());
        if ui
            .put(r, |ui: &mut Ui| ui.add_enabled(on, button))
            .on_hover_text(tip)
            .on_disabled_hover_text("Saved: nothing has changed since")
            .clicked()
        {
            self.save_asked = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("is-alive-tabs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn sample(name: &str, created: &str) -> Snapshot {
        let mut s = saved::sample();
        s.name = name.into();
        s.created = created.into();
        s
    }

    fn secrets() -> crate::redact::Overrides {
        crate::redact::Overrides {
            redact: vec!["4471".into()],
            allow: vec![],
            known: vec!["Bobcat2019".into()],
        }
    }

    /// A saved map's file holds its notes redacted as the Notes tab
    /// redacts now: a file opened from elsewhere at once, and a value
    /// redacted later (by hand, or a backup's secret loaded) is rewritten
    /// in the file at once, leaving its unsaved changes unsaved.
    #[test]
    fn saved_maps_files_are_redacted_when_the_redaction_changes() {
        let dir = temp("redact");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        t.redact(&crate::redact::Overrides {
            known: vec!["Bobcat2019".into()],
            ..Default::default()
        });
        let mut s = sample("Received", "2026-01-01T00:00:00Z");
        s.edits
            .notes
            .insert("sw".into(), "door code 4471, admin Bobcat2019".into());
        assert!(t.keep_new(s).is_ok());
        let path = t.saved[0].path.clone();
        let file = || std::fs::read_to_string(&path).unwrap();
        assert!(!file().contains("Bobcat2019"), "opened: redacted as here");
        assert!(file().contains("4471"));
        // An unsaved change, then 4471 redacted by hand.
        t.saved[0].view.kept.push("gw".into());
        let f = file();
        t.redact(&secrets());
        let after = file();
        assert!(
            !after.contains("4471") && after.contains("door code"),
            "{after}"
        );
        assert_ne!(f, after);
        assert!(
            t.saved[0].view.edits_differ(&t.saved[0].saved),
            "the pin still unsaved"
        );
        assert_eq!(
            saved::read(&path).unwrap().edits.kept,
            t.saved[0].saved.kept
        );
    }

    /// The Site Bundle's card notes say what about each card is inferred:
    /// its role (the mark on the card) and its uplink (a link nothing
    /// read shows). Nothing, for a card whose role and port were read.
    #[test]
    fn the_bundles_card_notes_say_what_is_inferred() {
        let mut live = MapView::new(None);
        live.map.nodes = saved::sample().map.nodes;
        let ids: Vec<String> = live.map.nodes.iter().map(|n| n.id.clone()).collect();
        for id in &ids {
            live.notes.insert(id.clone(), "seen".into());
        }
        let last = live.map.nodes.len() - 1;
        live.map.nodes[last]
            .chips
            .push(crate::inferred::WORD.into());
        live.map.nodes[last].up = Some((0, crate::map::Link::Assumed, None));
        let t = MapTabs::in_dir(live, None);
        let (_, json) = t.bundle_notes(&secrets()).expect("notes");
        let rows: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
        assert_eq!(
            rows[last]["inferred"],
            serde_json::json!(["role", "uplink"])
        );
        assert!(
            rows[..last]
                .iter()
                .all(|r| !r["inferred"].as_array().unwrap().contains(&"role".into()))
        );
    }

    /// The Site Bundle's card notes: redacted, without emoji style marks,
    /// and none from an example.
    #[test]
    fn the_bundles_card_notes_are_redacted() {
        let mut live = MapView::new(None);
        live.map.nodes = saved::sample().map.nodes;
        live.notes.insert(
            "sw".into(),
            "door code 4471\nadmin Bobcat2019 \u{26A0}\u{FE0F}\u{FE02}".into(),
        );
        let t = MapTabs::in_dir(live, None);
        let (n, json) = t.bundle_notes(&secrets()).expect("a note");
        assert_eq!(n, 1);
        assert!(
            !json.contains("4471") && !json.contains("Bobcat2019"),
            "{json}"
        );
        assert!(json.contains("REDACTED: by hand") && json.contains("REDACTED: from config"));
        assert!(!json.contains('\u{FE02}') && json.contains('\u{26A0}'));
        let mut t = t;
        t.live.note_scope = super::super::notes::Scope::Example("example-Acme.dc.html".into());
        assert!(t.bundle_notes(&secrets()).is_none());
    }

    #[test]
    fn saved_maps_come_back_after_a_restart_renamed_and_deleted() {
        let dir = temp("persist");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        assert!(t.saved.is_empty() && !t.bar);
        assert!(
            t.keep_new(sample("Head office", "2026-01-01T00:00:00Z"))
                .is_ok()
        );
        assert!(t.keep_new(sample("Branch", "2026-01-02T00:00:00Z")).is_ok());
        assert_eq!(t.shown, Some(1));
        assert!(t.bar);
        t.rename(0, "HQ main".into());
        assert_eq!(t.saved[0].path, dir.join("hq-main.json"));
        assert!(!dir.join("head-office.json").exists());
        // A restart: both back, in the order saved, the rename kept.
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        let names: Vec<&str> = t.saved.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["HQ main", "Branch"]);
        assert!(t.bar, "the bar shows once a map is saved");
        t.shown = Some(1);
        t.delete(0);
        assert_eq!(t.shown, Some(0), "still showing Branch");
        assert!(!dir.join("hq-main.json").exists());
        let t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        assert_eq!(t.saved.len(), 1);
        assert_eq!(t.saved[0].name, "Branch");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Compare › Other sites: another site's saved map, read from its
    /// file, is what the live map is compared with, named with its site.
    #[test]
    fn another_sites_map_can_be_compared_with() {
        let dir = temp("othersite");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hq-visit.json");
        saved::write(&path, &sample("HQ visit", "2026-10-14T10:00:00Z")).unwrap();
        let mut t = MapTabs::in_dir(MapView::new(None), None);
        t.others = Some((
            std::time::Instant::now(),
            vec![OtherSite {
                name: "Acme HQ (October)".into(),
                maps: vec![("HQ visit · Oct 14".into(), "HQ visit".into(), path)],
            }],
        ));
        let sweep = crate::tools::sweep::SweepTool::default();
        let export = crate::tools::export::ExportTool::default();
        let info = crate::net::hostinfo::HostInfo::default();
        let ov = crate::redact::Overrides::default();
        let src = Sources {
            sweep: &sweep,
            export: &export,
            info: &info,
            busy: false,
            note: false,
            legend: false,
            redact: &ov,
            animate: false,
            trace_hop: None,
        };
        let menu = t.tabs_menu(&src);
        assert_eq!(menu.others[0].0, "Acme HQ (October)");
        assert!(!menu.others_stale);
        t.compare_other(0, 0);
        let since = t.live.since.as_ref().expect("comparing");
        assert_eq!(since.name, "HQ visit (Acme HQ (October))");
        // A stale or missing index does nothing.
        t.compare_other(3, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_map_keeps_its_changes_once_updated() {
        let dir = temp("update");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        t.keep_new(sample("Site", "2026-01-01T00:00:00Z")).unwrap();
        let v = &mut t.saved[0].view;
        v.refresh_saved(&egui::Context::default());
        v.placed.insert("gw".into(), pos2(5.0, 5.0));
        assert!(
            t.saved[0].view.edits_differ(&t.saved[0].saved),
            "shown with a •"
        );
        // Live showing: Update with current still keeps the saved map's own
        // changes, not the live map.
        t.shown = None;
        t.update(0);
        assert!(!t.saved[0].view.edits_differ(&t.saved[0].saved));
        let back = saved::read(&t.saved[0].path).unwrap();
        assert_eq!(back.edits.placed.get("gw"), Some(&pos2(5.0, 5.0)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Closing the window with saved maps changed: Save writes each one,
    /// and names any it couldn't (which then shows, its changes kept).
    #[test]
    fn update_all_writes_every_changed_saved_map() {
        let dir = temp("update-all");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        t.keep_new(sample("A", "2026-01-01T00:00:00Z")).unwrap();
        t.keep_new(sample("B", "2026-01-02T00:00:00Z")).unwrap();
        t.keep_new(sample("C", "2026-01-03T00:00:00Z")).unwrap();
        for i in [0, 1] {
            let v = &mut t.saved[i].view;
            v.refresh_saved(&egui::Context::default());
            v.placed.insert("gw".into(), pos2(5.0, 5.0));
        }
        t.shown = None;
        assert_eq!(t.unsaved().len(), 2);
        // B's file can't be written: its path is a folder.
        let b = t.saved.iter().position(|s| s.name == "B").unwrap();
        let _ = std::fs::remove_file(&t.saved[b].path);
        std::fs::create_dir_all(&t.saved[b].path).unwrap();
        assert_eq!(t.update_all(), ["B"]);
        assert_eq!(t.unsaved(), ["B"], "B keeps its changes");
        assert_eq!(t.shown, Some(b), "and shows");
        let a = t.saved.iter().position(|s| s.name == "A").unwrap();
        let back = saved::read(&t.saved[a].path).unwrap();
        assert_eq!(back.edits.placed.get("gw"), Some(&pos2(5.0, 5.0)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One frame of the Map tab with nothing loaded: the text drawn, and
    /// where.
    fn draw(t: &mut MapTabs, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        fn texts(s: &Shape, out: &mut Vec<(String, Rect)>) {
            match s {
                Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
                Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let sweep = crate::tools::sweep::SweepTool::default();
        let export = crate::tools::export::ExportTool::default();
        let info = crate::net::hostinfo::HostInfo::default();
        let ov = crate::redact::Overrides::default();
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))),
            time: Some(ctx.input(|i| i.time) + 0.1),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let src = Sources {
                sweep: &sweep,
                export: &export,
                info: &info,
                busy: false,
                note: false,
                legend: false,
                redact: &ov,
                animate: false,
                trace_hop: None,
            };
            t.ui(ui, src);
        });
        out.textures_delta.clear();
        let mut found = Vec::new();
        for c in &out.shapes {
            texts(&c.shape, &mut found);
        }
        found
    }

    /// Save by the zoom controls (or Ctrl+S) writes a saved map's changes
    /// into it, and has nothing to do once they're saved.
    #[test]
    fn save_writes_a_saved_maps_changes() {
        let dir = temp("savebutton");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        t.keep_new(sample("Site", "2026-01-01T00:00:00Z")).unwrap();
        let ctx = egui::Context::default();
        for _ in 0..4 {
            draw(&mut t, &ctx, vec![]);
        }
        assert_eq!(t.save_state(), SaveState::Saved);
        t.saved[0].view.placed.insert("gw".into(), pos2(5.0, 5.0));
        assert_eq!(t.save_state(), SaveState::Changed);
        let shown = draw(&mut t, &ctx, vec![]);
        let at = shown
            .iter()
            .find(|(s, _)| s == "Save")
            .expect("Save by the zoom controls")
            .1
            .center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        draw(&mut t, &ctx, vec![egui::Event::PointerMoved(at)]);
        draw(&mut t, &ctx, vec![press(true)]);
        draw(&mut t, &ctx, vec![press(false)]);
        // Done at the start of the next frame.
        draw(&mut t, &ctx, vec![]);
        assert_eq!(t.save_state(), SaveState::Saved);
        let back = saved::read(&t.saved[0].path).unwrap();
        assert_eq!(back.edits.placed.get("gw"), Some(&pos2(5.0, 5.0)));
        // Ctrl+S does the same.
        t.saved[0].view.placed.insert("gw".into(), pos2(9.0, 9.0));
        let ctrl_s = egui::Event::Key {
            key: egui::Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        draw(&mut t, &ctx, vec![ctrl_s]);
        assert_eq!(t.save_state(), SaveState::Saved);
        let back = saved::read(&t.saved[0].path).unwrap();
        assert_eq!(back.edits.placed.get("gw"), Some(&pos2(9.0, 9.0)));
        assert_eq!(t.saved.len(), 1, "no copy made");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Save on an empty live map keeps nothing.
    #[test]
    fn save_on_an_empty_map_keeps_nothing() {
        let dir = temp("saveempty");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        assert_eq!(t.save_state(), SaveState::Live);
        let ctx = egui::Context::default();
        let ctrl_s = egui::Event::Key {
            key: egui::Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        draw(&mut t, &ctx, vec![ctrl_s]);
        assert!(t.saved.is_empty());
        assert_eq!(t.shown, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_stays_on_the_canvas_clear_of_the_legend() {
        let wide = Rect::from_min_size(pos2(240.0, 0.0), vec2(800.0, 500.0));
        let r = toggle_rect(wide).unwrap();
        assert!(zoom_row(wide.width()).all);
        assert_eq!(r.max.x, wide.max.x - 10.0 - 232.0 - 12.0);
        assert_eq!(corner_left(wide), r.min.x);
        assert_eq!(corner_top(wide), wide.max.y - 10.0 - CORNER_H);
        // 250 px (beside a floating inspector on the smallest window):
        // Centre and the % give way, and Save stays beside − + Fit rather
        // than climbing into the row above.
        let beside = Rect::from_min_size(pos2(240.0, 0.0), vec2(250.0, 500.0));
        let row = zoom_row(beside.width());
        assert!(!row.all && row.plus_minus);
        let r = toggle_rect(beside).unwrap();
        assert_eq!(r.max.x, beside.max.x - 10.0 - row.w - 12.0);
        assert_eq!(r.max.y, beside.max.y - 10.0);
        assert!(r.min.x >= beside.min.x + 8.0);
        // 160 px: above the zoom controls, inside the canvas.
        let narrow = Rect::from_min_size(pos2(240.0, 0.0), vec2(160.0, 500.0));
        let r = toggle_rect(narrow).unwrap();
        assert!(r.min.x >= narrow.min.x && r.max.y < narrow.max.y - 10.0 - CORNER_H);
        assert_eq!(
            corner_left(narrow),
            narrow.max.x - 10.0 - zoom_row(narrow.width()).w
        );
        // A legend above the corner's controls stays above Save too.
        assert!(corner_top(narrow) <= r.min.y);
        let tiny = Rect::from_min_size(pos2(240.0, 0.0), vec2(60.0, 500.0));
        assert!(toggle_rect(tiny).is_none());
    }

    /// One of this site's own saved maps opened again (Open… starts in its
    /// folder) shows its tab: no copy "Name (2)".
    #[test]
    fn opening_a_saved_map_of_this_site_shows_it() {
        let dir = temp("reopen");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        let text = saved::to_json(&sample("HQ visit", "2026-10-01T09:30:00Z"));
        t.open_file(Path::new("hq.json"), text.as_bytes()).unwrap();
        let own = t.saved[0].path.clone();
        t.shown = None;
        t.open_file(&own, &std::fs::read(&own).unwrap()).unwrap();
        assert_eq!(t.saved.len(), 1);
        assert_eq!(t.shown, Some(0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A saved map opened from a file (a colleague's, last month's) keeps
    /// the date it was saved, so Compare doesn't take it for today's
    /// visit. It's still kept with this site's maps, numbered beside one of
    /// its name; one with no date is dated now.
    #[test]
    fn a_saved_map_opened_from_a_file_keeps_its_date() {
        let dir = temp("keepdate");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        let old = sample("HQ visit", "2026-10-01T09:30:00Z");
        let text = saved::to_json(&old);
        t.open_file(Path::new("hq.json"), text.as_bytes()).unwrap();
        t.open_file(Path::new("hq.json"), text.as_bytes()).unwrap();
        let got: Vec<(&str, &str)> = t
            .saved
            .iter()
            .map(|s| (s.name.as_str(), s.created.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("HQ visit", "2026-10-01T09:30:00Z"),
                ("HQ visit (2)", "2026-10-01T09:30:00Z")
            ]
        );
        assert_eq!(
            saved::read(&t.saved[0].path).unwrap().created,
            "2026-10-01T09:30:00Z",
            "in its file too"
        );
        assert!(t.saved[0].path.starts_with(&dir));
        let undated = saved::to_json(&sample("Undated", ""));
        t.open_file(Path::new("u.json"), undated.as_bytes())
            .unwrap();
        let created = &t.saved[2].created;
        assert!(
            chrono::DateTime::parse_from_rfc3339(created).is_ok(),
            "{created}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Files the user opens go to the live map: a saved map on show gives
    /// way (once), and says so; the saved map stays in the bar.
    #[test]
    fn files_opened_bring_back_the_live_map() {
        let dir = temp("showlive");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        assert!(!t.show_live(), "Live already");
        t.keep_new(sample("Site", "2026-01-01T00:00:00Z")).unwrap();
        assert_eq!(t.shown, Some(0));
        assert!(t.show_live());
        assert_eq!(t.shown, None);
        assert_eq!(t.saved.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Saved maps bar's Open… is the Map's Open… (Config Export's
    /// dialog, every kind of file), and a saved map on show stays until
    /// something is read.
    #[test]
    fn the_bars_open_is_the_maps_open() {
        let dir = temp("baropen");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        t.keep_new(sample("Site", "2026-01-01T00:00:00Z")).unwrap();
        let sweep = crate::tools::sweep::SweepTool::default();
        let export = crate::tools::export::ExportTool::default();
        let info = crate::net::hostinfo::HostInfo::default();
        let ov = crate::redact::Overrides::default();
        let ctx = egui::Context::default();
        let mut frame = |events: Vec<egui::Event>| {
            fn texts(s: &Shape, out: &mut Vec<(String, Rect)>) {
                match s {
                    Shape::Text(t) => {
                        out.push((t.galley.text().to_string(), t.visual_bounding_rect()))
                    }
                    Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                    _ => {}
                }
            }
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))),
                time: Some(ctx.input(|i| i.time) + 0.1),
                ..Default::default()
            };
            let mut act = None;
            let mut out = ctx.run_ui(input, |ui| {
                act = t.ui(
                    ui,
                    Sources {
                        sweep: &sweep,
                        export: &export,
                        info: &info,
                        busy: false,
                        note: false,
                        legend: false,
                        redact: &ov,
                        animate: false,
                        trace_hop: None,
                    },
                );
            });
            out.textures_delta.clear();
            let mut found = Vec::new();
            for c in &out.shapes {
                texts(&c.shape, &mut found);
            }
            (found, act)
        };
        let mut shown = Vec::new();
        for _ in 0..4 {
            shown = frame(vec![]).0;
        }
        let at = shown
            .iter()
            .find(|(s, _)| s == "Open files…")
            .expect("Open files… in the bar")
            .1
            .center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![press(true)]);
        let (_, act) = frame(vec![press(false)]);
        assert!(matches!(act, Some(Action::Open)));
        assert_eq!(t.shown, Some(0), "nothing read yet: the saved map stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_isnt_a_saved_map_is_refused() {
        let mut t = MapTabs::in_dir(MapView::new(None), None);
        assert!(
            t.open_file(Path::new("x.json"), b"{\"format\": \"other\"}")
                .is_err()
        );
        assert!(t.saved.is_empty());
        // No settings folder: nowhere to keep it.
        let good = saved::to_json(&saved::sample());
        assert!(t.open_file(Path::new("x.json"), good.as_bytes()).is_err());
    }

    #[test]
    fn maps_with_the_same_name_are_told_apart() {
        let dir = temp("names");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        for _ in 0..3 {
            t.keep_new(sample("Acme tree", "2026-01-01T00:00:00Z"))
                .unwrap();
        }
        let names: Vec<&str> = t.saved.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Acme tree", "Acme tree (2)", "Acme tree (3)"]);
        // Renamed to a name taken: a number too; its own name is free.
        assert_eq!(t.unique_name("Acme tree", Some(1)), "Acme tree (2)");
        assert_eq!(t.unique_name("Acme tree (3)", Some(2)), "Acme tree (3)");
        assert_eq!(short("Short"), "Short");
        let long = short(&"x".repeat(80));
        assert_eq!(long.chars().count(), LABEL_MAX);
        assert!(long.ends_with('…'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_saved_map_is_is_kept_after_a_restart() {
        let dir = temp("purpose");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        t.keep_new(sample("Site", "2026-01-01T00:00:00Z")).unwrap();
        assert_eq!(t.saved[0].view.purpose, Purpose::AsFound);
        // An unsaved change stays unsaved.
        t.saved[0].view.placed.insert("gw".into(), pos2(5.0, 5.0));
        t.set_purpose(0, Purpose::Plan);
        assert_eq!(t.saved[0].view.purpose, Purpose::Plan);
        let t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        assert_eq!(t.saved[0].view.purpose, Purpose::Plan);
        assert!(!t.saved[0].saved.placed.contains_key("gw"));
        assert_eq!(purpose_note(Purpose::AsFound, 0), None);
        assert_eq!(
            purpose_note(Purpose::Plan, 0).as_deref(),
            Some("Plan — drawn by hand, not discovered")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shared_training_map_opens_as_one_and_stays_one() {
        let dir = temp("training");
        let mut t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        let mut s = sample("Practice", "2026-01-01T00:00:00Z");
        s.purpose = Purpose::Training;
        s.faults = vec![saved::Fault {
            card: Some("sw".into()),
            title: "Secret loop".into(),
            detail: "on port 7".into(),
        }];
        let text = saved::to_json(&s);
        t.open_file(Path::new("practice.json"), text.as_bytes())
            .unwrap();
        let v = &t.saved[0].view;
        assert_eq!((v.purpose, v.faults.len()), (Purpose::Training, 1));
        let note = purpose_note(v.purpose, v.faults.len()).unwrap();
        assert!(note.ends_with("Answer key: 1 fault, hidden"), "{note}");
        assert!(!note.contains("Secret") && !note.contains("port 7"));
        // With an answer key it can't be called as found (or a plan).
        t.set_purpose(0, Purpose::AsFound);
        t.set_purpose(0, Purpose::Plan);
        assert_eq!(t.saved[0].view.purpose, Purpose::Training);
        // Kept through a rename, an update and a restart.
        t.rename(0, "Practice 2".into());
        t.update(0);
        let t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        let v = &t.saved[0].view;
        assert_eq!((v.purpose, v.faults.len()), (Purpose::Training, 1));
        assert_eq!(v.faults[0].title, "Secret loop");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_that_couldnt_be_read_are_kept_to_be_told() {
        let dir = temp("skipped");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("garbage.json"), "not json").unwrap();
        let t = MapTabs::in_dir(MapView::new(None), Some(dir.clone()));
        assert_eq!(t.skipped.len(), 1);
        assert!(t.skipped[0].starts_with("garbage.json"));
        assert!(t.bar && !t.told, "the bar shows the note");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Map → Clear map starts the live map over but keeps what's the
    /// user's: the layout, Clients, panels, redaction and the notes store.
    #[test]
    fn clear_map_keeps_the_users_settings() {
        let mut live = MapView::new(Some(Mode::Zones));
        live.clients = Clients::All;
        live.links = Links::Common;
        live.trace_wan = true;
        live.hidden.insert(Zone::Wireless);
        live.side = false;
        live.legend = false;
        live.ov.known = vec!["Bobcat2019".into()];
        live.note_store = Some(crate::map::view::notes::Store::at(None));
        live.notes.insert("gw".into(), "spare in closet 2".into());
        live.placed.insert("gw".into(), egui::pos2(1.0, 2.0));
        let mut t = MapTabs::in_dir(live, None);
        t.clear_live();
        let v = &t.live;
        assert_eq!(v.mode, Some(Mode::Zones));
        assert_eq!(v.clients, Clients::All);
        assert_eq!((v.links, v.lay.links), (Links::Common, Links::Common));
        assert!(v.trace_wan && v.hidden.contains(&Zone::Wireless));
        assert!(!v.side && !v.legend);
        assert_eq!(v.ov.known, ["Bobcat2019"]);
        assert!(v.note_store.is_some(), "card notes are still kept");
        assert!(
            v.notes.is_empty() && v.placed.is_empty(),
            "the map starts over"
        );
        assert_eq!(t.shown, None);
    }

    /// Another site: the view choices carry over as with Clear map, but the
    /// last site's redaction doesn't (its allow list, its configs' secrets),
    /// whether the live map is carried or starts over.
    #[test]
    fn a_site_switch_keeps_the_view_and_drops_the_last_sites_secrets() {
        for keep_live in [false, true] {
            let mut live = MapView::new(Some(Mode::Tree));
            live.clients = Clients::Some;
            live.links = Links::Confirmed;
            live.ov.known = vec!["Bobcat2019".into()];
            live.ov.allow = vec!["192.0.2.10".into()];
            let mut t = MapTabs::in_dir(live, None);
            t.switch_site(keep_live);
            let v = &t.live;
            assert_eq!(v.mode, Some(Mode::Tree), "keep_live {keep_live}");
            assert_eq!(v.clients, Clients::Some);
            assert_eq!(v.links, Links::Confirmed);
            assert_eq!(
                v.ov,
                crate::redact::Overrides::default(),
                "keep_live {keep_live}"
            );
        }
    }
}
