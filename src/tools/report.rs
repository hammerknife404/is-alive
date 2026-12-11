//! Site report (the nav's VISIT row, or the site menu): one web page that
//! documents the visit, put together from what the other tabs hold. The
//! page itself is written by `crate::report`; this is the window that
//! picks what goes in.

use crate::log::Log;
use crate::map::view::MapTabs;
use crate::net::hostinfo::HostInfo;
use crate::report::{self, MapPart, Parts, Report, Run};
use crate::tools::bundle::{log_targets, part_row};
use crate::tools::notes::NotesTool;
use crate::widgets;
use eframe::egui::{self, RichText, Ui};

/// What the report can draw on, borrowed from the other tabs each frame.
pub struct Sources<'a> {
    pub map: &'a MapTabs,
    /// What the live map is built from.
    pub map_src: crate::map::view::Sources<'a>,
    pub log: &'a Log,
    pub info: &'a HostInfo,
    pub notes: &'a NotesTool,
}

pub struct ReportTool {
    pub open: bool,
    title: String,
    use_picture: bool,
    use_findings: bool,
    use_changes: bool,
    use_infra: bool,
    use_clients: bool,
    use_notes: bool,
    /// Off by default: Results can hold other clients' hosts and domains.
    use_results: bool,
    /// What the map gives, without its picture, for the rows: worked out
    /// again when the map changes (once a second at most during a sweep).
    preview: Option<(u64, Option<MapPart>)>,
    previewed_at: f64,
    /// What `risks` found last, by a hash of the text it looked at.
    risk_memo: Option<(u64, Vec<String>)>,
}

impl Default for ReportTool {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            use_picture: true,
            use_findings: true,
            use_changes: true,
            use_infra: true,
            use_clients: true,
            use_notes: true,
            use_results: false,
            preview: None,
            previewed_at: f64::NEG_INFINITY,
            risk_memo: None,
        }
    }
}

impl ReportTool {
    /// Another site opened: its name as the title.
    pub fn for_site(&mut self, name: Option<&str>) {
        self.title = name
            .map(|n| crate::input::line(n, crate::input::Field::Text.max()))
            .unwrap_or_default();
        self.preview = None;
    }

    /// The Site report window; call every frame.
    pub fn window(&mut self, ctx: &egui::Context, src: Sources) {
        if !self.open {
            return;
        }
        let key = src.map.report_key();
        let now = ctx.input(|i| i.time);
        let stale = self.preview.as_ref().is_none_or(|(k, _)| *k != key);
        if stale && (self.preview.is_none() || now - self.previewed_at >= 1.0) {
            self.preview = Some((key, src.map.report(&src.map_src, false)));
            self.previewed_at = now;
        } else if stale {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        if self.title.trim().is_empty()
            && let Some(t) = self
                .preview
                .as_ref()
                .and_then(|(_, m)| m.as_ref())
                .map(|m| m.title.trim())
                .filter(|t| !t.is_empty())
        {
            self.title = crate::input::line(t, crate::input::Field::Text.max());
        }
        let mut open = self.open;
        widgets::window(
            ctx,
            "report",
            "Site report",
            &mut open,
            |w| w.resizable(false).default_width(560.0),
            |ui| {
                ui.set_width(560.0);
                self.body(ui, &src);
            },
        );
        self.open = open;
    }

    /// What goes in (scrolling on a short window), then Save report… in
    /// a row of its own at the foot, always on screen.
    fn body(&mut self, ui: &mut Ui, src: &Sources) {
        // The window's title bar, its margins and the foot row: the rest of
        // the window's height is the parts', so the foot stays on screen at
        // 400 points tall.
        let room = (ui.ctx().content_rect().height() - 150.0).max(120.0);
        let chosen = egui::ScrollArea::vertical()
            .id_salt("report_parts")
            .max_height(room)
            .auto_shrink([false, true])
            .show(ui, |ui| self.parts_ui(ui, src))
            .inner;
        ui.separator();
        ui.horizontal(|ui| {
            ui.weak("A web page: opens in any browser, prints to PDF from there.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let save = ui
                    .add_enabled(chosen, widgets::primary("Save report…"))
                    .on_hover_text("Save the page; open it in a browser to read, send or print")
                    .on_disabled_hover_text("Nothing to report yet");
                if save.clicked() {
                    self.save(src);
                }
            });
        });
    }

    /// The title and the parts to include, with what each holds; whether
    /// anything ticked has something in it.
    fn parts_ui(&mut self, ui: &mut Ui, src: &Sources) -> bool {
        ui.weak(
            "One web page that documents the visit: for the client, the ticket or the next \
             technician.",
        );
        ui.add_space(4.0);
        egui::Grid::new("report_form")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Title");
                widgets::line(
                    ui,
                    crate::input::Field::Text,
                    &mut self.title,
                    380.0,
                    "Client or site name",
                );
                ui.end_row();
            });
        ui.separator();

        let map = self.preview.as_ref().and_then(|(_, m)| m.as_ref());
        const NO_MAP: &str = "Nothing on the map yet: run a Full scan or a Subnet Sweep";
        let runs = src.log.entries.len();
        let targets = log_targets(src.log);
        let hits = src.notes.hits();
        ui.label(RichText::new("Includes").strong());
        egui::Grid::new("report_parts")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                part_row(
                    ui,
                    &mut self.use_picture,
                    "Map",
                    map.map(|m| format!("{} as laid out on the Map tab, on white", m.source)),
                    NO_MAP,
                );
                part_row(
                    ui,
                    &mut self.use_findings,
                    "Findings",
                    map.map(|m| match m.findings.len() {
                        0 => "None found".to_string(),
                        _ => counts(&m.findings),
                    }),
                    NO_MAP,
                );
                part_row(
                    ui,
                    &mut self.use_changes,
                    "Changes since",
                    map.and_then(|m| m.since.as_ref())
                        .map(|s| format!("“{}” ({}) · {}", s.name, s.day, s.diff.counts())),
                    "More › Compare on the Map tab picks the last visit's saved map",
                );
                let clients = map.map_or(0, |m| m.devices.iter().filter(|d| d.client).count());
                part_row(
                    ui,
                    &mut self.use_infra,
                    "Infrastructure",
                    map.map(|m| {
                        format!(
                            "{}: role, IP, MAC, vendor, uplink, open ports, card notes",
                            widgets::plural(m.devices.len() - clients, "device", "devices")
                        )
                    }),
                    NO_MAP,
                );
                part_row(
                    ui,
                    &mut self.use_clients,
                    "Clients",
                    (clients > 0).then(|| {
                        format!(
                            "{}: every one known, whatever the map shows",
                            widgets::plural(clients, "client", "clients")
                        )
                    }),
                    "No clients on the map",
                );
                part_row(
                    ui,
                    &mut self.use_notes,
                    "Tech notes",
                    (!src.notes.is_empty()).then(|| match hits.len() {
                        0 => "Redacted as in Notes · nothing redacted".to_string(),
                        _ => format!("Redacted as in Notes · {}", crate::redact::summary(&hits)),
                    }),
                    "Nothing in Notes yet",
                );
                part_row(
                    ui,
                    &mut self.use_results,
                    "Results log",
                    (runs > 0).then(|| match targets.is_empty() {
                        true => widgets::plural(runs, "run", "runs"),
                        false => format!(
                            "{}: {}",
                            widgets::plural(runs, "run", "runs"),
                            targets.join(", ")
                        ),
                    }),
                    "Nothing in Results yet",
                );
            });
        let parts = self.parts();
        let chosen = (map.is_some()
            && (parts.picture
                || parts.findings
                || parts.infra
                || (parts.clients && clients_in(map) > 0)
                || (parts.changes && map.is_some_and(|m| m.since.is_some()))))
            || (self.use_notes && !src.notes.is_empty())
            || (self.use_results && runs > 0);
        // Notes aren't scanned when they're redacted: say what's still in
        // them before the page is saved.
        let map_key = self.preview.as_ref().map_or(0, |(k, _)| *k);
        let risky = risks(
            &mut self.risk_memo,
            self.use_notes,
            &parts,
            src,
            map,
            map_key,
        );
        if !risky.is_empty() {
            ui.separator();
            widgets::warning(ui, &format!("The notes still hold {}", risky.join(", ")))
                .on_hover_text(
                    "Notes are redacted only where you marked a value in Notes. Mark these \
                     (or take them out) before saving if the client shouldn't see them, or \
                     untick Tech notes.",
                );
        }
        chosen
    }

    fn parts(&self) -> Parts {
        Parts {
            picture: self.use_picture,
            findings: self.use_findings,
            changes: self.use_changes,
            infra: self.use_infra,
            clients: self.use_clients,
        }
    }

    /// Put the page together and ask where to save it. The map is drawn
    /// now, as it's laid out; the page is written once a file is picked.
    fn save(&mut self, src: &Sources) {
        let parts = self.parts();
        let any_map =
            parts.picture || parts.findings || parts.changes || parts.infra || parts.clients;
        let map = any_map
            .then(|| src.map.report(&src.map_src, parts.picture))
            .flatten();
        let (from, from_scan) = scanned_from(src);
        let runs = if self.use_results {
            src.log
                .entries
                .iter()
                .map(|e| Run {
                    tool: e.tool.to_string(),
                    target: e.target().map(str::to_string),
                    started: e.started.clone(),
                    ended: e.ended.clone(),
                    text: e.text.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };
        let r = Report {
            title: self.title.trim().to_string(),
            made: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            from,
            from_scan,
            redacted: if self.use_notes && !src.notes.is_empty() {
                let hits = src.notes.hits();
                if hits.is_empty() {
                    String::new()
                } else {
                    crate::redact::summary(&hits)
                }
            } else {
                String::new()
            },
            map,
            parts,
            notes: (self.use_notes && !src.notes.is_empty()).then(|| src.notes.sanitized_plain()),
            runs,
        };
        let name = file_name(
            &r.title,
            &chrono::Local::now().format("%Y-%m-%d").to_string(),
        );
        widgets::save_made(name, "Web page", vec!["html", "htm"], move || {
            Ok(report::html(&r).into_bytes())
        });
    }
}

/// Where the report's data came from: the sweep on the live map's own
/// LAN and gateway when it has one (true), else this computer's now
/// (false: the report says it was made there, not scanned from there).
fn scanned_from(src: &Sources) -> (Vec<(&'static str, String)>, bool) {
    let scan = (src.map.showing_live() && src.map.shows_sweep(&src.map_src))
        .then(|| src.map_src.sweep.scanned_from())
        .flatten()
        .filter(|s| s.lan.is_some() || s.gateway.is_some());
    let info = scan.unwrap_or(src.info);
    // The public address is read later; it's this site's only if the
    // computer is still on the scan's LAN.
    let wan = info
        .wan
        .or_else(|| scan.filter(|s| s.lan == src.info.lan).and(src.info.wan));
    let from = [
        ("LAN", info.lan.map(|(ip, b)| format!("{ip}/{b}"))),
        ("Gateway", info.gateway.map(|g| g.to_string())),
        ("WAN", wan.map(|w| w.to_string())),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k, v.filter(|s| !s.is_empty())?)))
    .collect();
    (from, scan.is_some())
}

/// What in the notes going in still looks like it shouldn't (full MACs,
/// DOMAIN\\user logons, pasted scan XML): the technician notes as they'd
/// be written, and the notes of the cards that will be saved (none when
/// Infrastructure and Clients are both unticked). Looked at again only
/// when the notes, the map or the ticks change, not every frame: the key
/// is the notes' redaction cache key and the map preview's key, so no
/// text is copied or hashed while nothing changes.
fn risks(
    memo: &mut Option<(u64, Vec<String>)>,
    use_notes: bool,
    parts: &Parts,
    src: &Sources,
    map: Option<&MapPart>,
    map_key: u64,
) -> Vec<String> {
    use std::hash::{Hash, Hasher};
    let notes = use_notes && !src.notes.is_empty();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (
        notes.then(|| src.notes.clean_key()),
        map.is_some().then_some(map_key),
        parts.infra,
        parts.clients,
    )
        .hash(&mut h);
    let key = h.finish();
    if let Some((k, r)) = memo
        && *k == key
    {
        return r.clone();
    }
    let mut text = String::new();
    if notes {
        // The words, each photo still its marker: a photo's data isn't
        // notes, and copying it every change would cost megabytes.
        text += &crate::theme::strip_emoji_styles(&src.notes.sanitized_words());
    }
    let saved = |d: &&report::Device| if d.client { parts.clients } else { parts.infra };
    for d in map
        .map(|m| m.devices.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(saved)
    {
        text.push('\n');
        text += &d.note;
    }
    let r = report::note_risks(&text);
    *memo = Some((key, r.clone()));
    r
}

fn clients_in(map: Option<&MapPart>) -> usize {
    map.map_or(0, |m| m.devices.iter().filter(|d| d.client).count())
}

/// "1 high · 2 med · 3 low".
fn counts(f: &[report::Finding]) -> String {
    use crate::map::Sev;
    [Sev::High, Sev::Med, Sev::Low]
        .into_iter()
        .filter_map(|s| {
            let n = f.iter().filter(|x| x.sev == s).count();
            (n > 0).then(|| format!("{n} {}", s.label()))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// "Harbor Dental — Front office" on 2026-11-09 →
/// "harbor-dental-front-office-report-2026-11-09.html"; no title,
/// "site-report-2026-11-09.html".
fn file_name(title: &str, day: &str) -> String {
    let mut slug = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_end_matches('-').chars().take(60).collect();
    match slug.trim_end_matches('-') {
        "" => format!("site-report-{day}.html"),
        s => format!("{s}-report-{day}.html"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_from_the_title() {
        assert_eq!(
            file_name("Harbor Dental — Front office", "2026-11-09"),
            "harbor-dental-front-office-report-2026-11-09.html"
        );
        assert_eq!(
            file_name("  ../..  ", "2026-11-09"),
            "site-report-2026-11-09.html"
        );
        assert_eq!(file_name("", "2026-11-09"), "site-report-2026-11-09.html");
    }
}
