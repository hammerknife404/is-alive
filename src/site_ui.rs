//! The site switcher: the chip beside the app's name, its menu (the sites,
//! the Claude Handoff and the Site report, new, rename, delete), the dialogs
//! it opens, and the switch itself.
//! See site.rs for what a site keeps.

use crate::{App, VERSION, site, theme, widgets};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

/// What the site dialog is asking.
pub(crate) enum SiteAsk {
    /// Open the site in `to` (None: Scratch), called `name`.
    Switch {
        to: Option<String>,
        name: String,
    },
    New {
        name: String,
        carry: bool,
        err: Option<String>,
    },
    Rename {
        name: String,
        err: Option<String>,
    },
    Delete {
        folder: String,
        name: String,
    },
}

impl App {
    /// The open site's chip, beside the app's name: click for the sites.
    pub(crate) fn site_chip(&mut self, ui: &mut egui::Ui) {
        let scratch = site::current().is_none();
        let accent = theme::accent();
        let (fill, stroke, dot) = if scratch {
            let v = ui.visuals();
            (
                v.widgets.inactive.weak_bg_fill,
                v.widgets.inactive.bg_stroke.color,
                v.weak_text_color(),
            )
        } else {
            (
                accent.gamma_multiply(0.18),
                accent.gamma_multiply(0.7),
                widgets::ok(),
            )
        };
        let mut job = egui::text::LayoutJob::default();
        let style = ui.style().clone();
        RichText::new("● ").color(dot).append_to(
            &mut job,
            &style,
            egui::FontSelection::Default,
            egui::Align::Center,
        );
        // A long site name (up to 80 characters) is cut to about a third of
        // the title bar, so the tools beside it keep their room; the whole
        // name is on hover.
        let room = (ui.ctx().content_rect().width() * 0.3).max(120.0);
        let shown = short_name(&self.site_name, (room / 8.0) as usize);
        let cut = shown != self.site_name;
        RichText::new(format!("{shown} ▾"))
            .color(ui.visuals().strong_text_color())
            .append_to(
                &mut job,
                &style,
                egui::FontSelection::Default,
                egui::Align::Center,
            );
        let chip = ui
            .add(
                egui::Button::new(job)
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, stroke))
                    .corner_radius(crate::theme::R_CONTROL),
            )
            .on_hover_text(if scratch {
                "No site open: Scratch. Click to open a site or make one, so this visit's notes, maps and configs stay together.".to_string()
            } else if cut {
                format!(
                    "{}\n\nThe site open now: Configs, Map, Notes, Results and the Claude Handoff work on it. Click to switch or make a site.",
                    self.site_name
                )
            } else {
                "The site open now: Configs, Map, Notes, Results and the Claude Handoff work on it. Click to switch or make a site.".to_string()
            });
        if chip.clicked() {
            self.sites = site::list();
        }
        let mut ask = None;
        let mut bundle = false;
        let mut report = false;
        let current = site::current();
        // New site… starts from what's open when Scratch holds this visit's
        // work already (it was begun before a site was made); else empty.
        let scratch_holds = current.is_none()
            && (!self.notes.is_empty()
                || !self.log.entries.is_empty()
                || self.sweep.finished().is_some()
                || !self.export.remembered_paths().is_empty());
        egui::Popup::menu(&chip)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(380.0);
                ui.weak(RichText::new("SITES").small());
                for s in &self.sites {
                    let open = s.folder == current;
                    let mut parts = Vec::new();
                    if open {
                        parts.push("Open now".to_string());
                    } else if s.folder.is_none() {
                        parts.push("No site".to_string());
                    } else {
                        parts.push(site::when(&s.opened));
                    }
                    if s.configs > 0 {
                        parts.push(widgets::plural(s.configs, "config", "configs"));
                    }
                    if s.maps > 0 {
                        parts.push(widgets::plural(s.maps, "saved map", "saved maps"));
                    }
                    if s.words > 0 {
                        parts.push(format!(
                            "notes {}",
                            widgets::plural(s.words, "word", "words")
                        ));
                    }
                    parts.retain(|p| !p.is_empty());
                    let mut job = egui::text::LayoutJob::default();
                    let style = ui.style().clone();
                    RichText::new(&s.name)
                        .color(ui.visuals().strong_text_color())
                        .append_to(
                            &mut job,
                            &style,
                            egui::FontSelection::Default,
                            egui::Align::Center,
                        );
                    RichText::new(format!("\n{}", parts.join(" · ")))
                        .small()
                        .color(ui.visuals().weak_text_color())
                        .append_to(
                            &mut job,
                            &style,
                            egui::FontSelection::Default,
                            egui::Align::Center,
                        );
                    if ui
                        .add(egui::Button::selectable(open, job))
                        .on_hover_text(format!("Kept in {}", s.path.display()))
                        .clicked()
                    {
                        if !open {
                            ask = Some(SiteAsk::Switch {
                                to: s.folder.clone(),
                                name: s.name.clone(),
                            });
                        }
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .button("Claude Handoff…")
                    .on_hover_text("Zip this site for /unifidump and /mapnetwork")
                    .clicked()
                {
                    bundle = true;
                    ui.close();
                }
                if ui
                    .button("Site report…")
                    .on_hover_text(
                        "This site's visit on one web page, for the client or the ticket",
                    )
                    .clicked()
                {
                    report = true;
                    ui.close();
                }
                ui.separator();
                if ui.button("New site…").clicked() {
                    ask = Some(SiteAsk::New {
                        name: String::new(),
                        carry: scratch_holds,
                        err: None,
                    });
                    ui.close();
                }
                if ui
                    .add_enabled(current.is_some(), egui::Button::new("Rename this site…"))
                    .on_disabled_hover_text("Scratch isn't a site")
                    .clicked()
                {
                    ask = Some(SiteAsk::Rename {
                        name: self.site_name.clone(),
                        err: None,
                    });
                    ui.close();
                }
                let others: Vec<&site::Info> = self
                    .sites
                    .iter()
                    .filter(|s| s.folder.is_some() && s.folder != current)
                    .collect();
                ui.add_enabled_ui(!others.is_empty(), |ui| {
                    ui.menu_button("Delete a site…", |ui| {
                        for s in others {
                            if ui.button(&s.name).clicked() {
                                ask = Some(SiteAsk::Delete {
                                    folder: s.folder.clone().unwrap_or_default(),
                                    name: s.name.clone(),
                                });
                                ui.close();
                            }
                        }
                    });
                });
            });
        if ask.is_some() {
            self.site_ask = ask;
        }
        if bundle {
            self.bundle.open = true;
        }
        if report {
            self.report.open = true;
        }
    }

    /// The dialog the switcher opened, if any.
    pub(crate) fn site_dialog(&mut self, ctx: &egui::Context) {
        if self.site_ask.is_none() {
            return;
        }
        let busy = self.switch_busy();
        // Runs going (not a read or a pick under way): they can be stopped
        // from here, and the switch made once they've ended.
        let runs = self.runs_block_switch().then(|| self.running_names());
        // Autosave is off and the notes changed: a switch would drop them.
        let unsaved_notes = self.notes.unsaved();
        let unsaved = self.map.unsaved();
        let here = self.site_name.clone();
        let remembered = self.site_configs.len();
        let scratch = site::current().is_none();
        let keep = self.look.results_keep;
        let Some(ask) = &mut self.site_ask else {
            return;
        };
        let mut done = None;
        let mut close = false;
        let mut stop_then = None;
        let modal = egui::Modal::new(egui::Id::new("site_dialog")).show(ctx, |ui| {
            ui.set_max_width(480.0);
            match ask {
                SiteAsk::Switch { to, name } => {
                    ui.strong(format!("Switch to {name}?"));
                    ui.add_space(4.0);
                    ui.columns(2, |c| {
                        c[0].strong(format!("{here} keeps"));
                        c[0].label("• Its notes");
                        c[0].label("• Its saved maps and card notes");
                        if keep {
                            c[0].label(if scratch {
                                "• Its Results, for a day"
                            } else {
                                "• Its Results"
                            });
                        }
                        if !scratch {
                            c[0].label(match remembered {
                                0 => "• No configs to remember".to_string(),
                                1 => "• 1 config, by where it is".to_string(),
                                n => format!("• {n} configs, by where they are"),
                            });
                        }
                        c[1].strong("Then cleared from memory");
                        c[1].label("• The configs, and their passwords and keys");
                        c[1].label("• The sweep and the live map");
                        c[1].label("• Results and the Claude Handoff's details");
                    });
                    ui.add_space(4.0);
                    ui.weak(if to.is_some() {
                        let results = if keep { ", its Results" } else { "" };
                        format!("{name} opens as it was left: its notes and maps{results}, its configs read again from where they are.")
                    } else {
                        "Scratch is no site: the notes and maps kept outside any site.".to_string()
                    });
                    if !unsaved.is_empty() {
                        ui.colored_label(
                            widgets::warn(),
                            format!(
                                "Saved map{} with changes not saved: {}. Update {} first, or the changes are lost.",
                                plural(unsaved.len()),
                                unsaved.join(", "),
                                if unsaved.len() == 1 { "it" } else { "them" }
                            ),
                        );
                    }
                    if unsaved_notes {
                        ui.colored_label(
                            widgets::warn(),
                            format!("The notes have changes not saved. Save them in {here} first?"),
                        );
                    }
                    match (&runs, busy) {
                        (Some(names), _) if !names.is_empty() => {
                            widgets::warning(
                                ui,
                                &format!(
                                    "{} running: stop {} to switch.",
                                    crate::and_list(names),
                                    if names.len() == 1 { "it" } else { "them" }
                                ),
                            );
                        }
                        (_, Some(why)) => {
                            widgets::warning(ui, why);
                        }
                        _ => {}
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if let Some(names) = runs.as_ref().filter(|n| !n.is_empty()) {
                            let label = if names.len() == 1 {
                                "Stop it and switch"
                            } else {
                                "Stop them and switch"
                            };
                            if ui
                                .button(label)
                                .on_hover_text(
                                    "As each one's ■ Stop: what it found so far goes to Results, \
                                     with this site. The switch follows once they've ended.",
                                )
                                .clicked()
                            {
                                stop_then = Some((to.clone(), unsaved_notes));
                            }
                        } else if unsaved_notes {
                            if ui
                                .add_enabled(busy.is_none(), egui::Button::new("Save notes and switch"))
                                .clicked()
                            {
                                done = Some((to.clone(), false, true));
                            }
                            if ui
                                .add_enabled(
                                    busy.is_none(),
                                    egui::Button::new(RichText::new("Switch, don't save").color(widgets::bad())),
                                )
                                .clicked()
                            {
                                done = Some((to.clone(), false, false));
                            }
                        } else if ui.add_enabled(busy.is_none(), egui::Button::new("Switch")).clicked() {
                            done = Some((to.clone(), false, false));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                SiteAsk::New { name, carry, err } => {
                    ui.strong("New site");
                    ui.label("Name");
                    let r = widgets::line(
                        ui,
                        crate::input::Field::Text,
                        name,
                        440.0,
                        "Client and building, e.g. Harbor Dental front office",
                    );
                    // Enter while the name has (or just had) the keyboard.
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && (r.has_focus() || r.lost_focus());
                    // The name has the keyboard when the dialog opens.
                    if !enter && ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.add_space(4.0);
                    ui.label("Start with");
                    ui.radio_value(carry, false, "An empty site");
                    ui.radio_value(carry, true, format!("What's open now ({here}: the notes, configs and map as they are)"));
                    ui.weak("Kept in your profile folder under sites: the notes (redacted), saved maps and card notes. Configs stay where they are; the site remembers their paths.");
                    widgets::error(ui, err);
                    if !*carry && let Some(why) = busy {
                        widgets::warning(ui, &format!("{why} Or start with what's open."));
                    }
                    if !*carry && unsaved_notes {
                        ui.weak(format!("The notes' changes not saved are saved in {here} first."));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let ok = !name.trim().is_empty() && (*carry || busy.is_none());
                        if ui.add_enabled(ok, egui::Button::new("Create and open")).clicked() || (ok && enter) {
                            match site::create(name) {
                                Ok(folder) => done = Some((Some(folder), *carry, !*carry)),
                                Err(e) => *err = Some(e),
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                SiteAsk::Rename { name, err } => {
                    ui.strong("Rename this site");
                    let r = widgets::line(ui, crate::input::Field::Text, name, 440.0, "Site name");
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && (r.has_focus() || r.lost_focus());
                    if !enter && ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    widgets::error(ui, err);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Rename").clicked() || enter {
                            match site::current().map(|f| site::rename(&f, name)) {
                                Some(Ok(())) => {
                                    self_rename(ctx);
                                    close = true;
                                }
                                Some(Err(e)) => *err = Some(e),
                                None => close = true,
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                SiteAsk::Delete { folder, name } => {
                    ui.strong(format!("Delete {name}?"));
                    ui.label("Its notes, saved maps and card notes are deleted from this computer. The configs it opened stay where they are.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button(RichText::new("Delete").color(widgets::bad()))
                            .clicked()
                        {
                            match site::delete(folder) {
                                Ok(()) => widgets::toast(format!("{name} deleted"), true),
                                Err(e) => widgets::toast(format!("Couldn't delete {name}: {e}"), false),
                            }
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
            }
        });
        if close || modal.should_close() {
            self.site_ask = None;
        }
        if renamed(ctx) {
            self.site_name = site::name();
            self.retitle(ctx);
        }
        if let Some((to, carry, save_notes)) = done {
            self.site_ask = None;
            self.switch_site(ctx, to, carry, save_notes);
        }
        if let Some((to, save_notes)) = stop_then {
            self.site_ask = None;
            crate::job::stop_all();
            self.after_stop = Some(crate::AfterStop::Switch { to, save_notes });
        }
    }

    /// Save the open site, clear what's in memory, and open `to` (None:
    /// Scratch). With `carry`, a new site takes what's open along instead.
    /// `save_notes`: write the notes first even with Autosave off (the user
    /// chose to); otherwise they're saved only if Autosave is on.
    pub(crate) fn switch_site(
        &mut self,
        ctx: &egui::Context,
        to: Option<String>,
        carry: bool,
        save_notes: bool,
    ) {
        let now = ctx.input(|i| i.time);
        // Carried out of Scratch: its copies go once the new site has them.
        let scratch = (carry && site::current().is_none())
            .then(site::dir)
            .flatten();
        // What's open is saved where it belongs first.
        self.notes.set_elsewhere(self.map.note_texts());
        if save_notes {
            self.notes.save_now();
        } else {
            self.notes.flush();
        }
        // Notes that couldn't be saved here would be dropped by the switch
        // (carried ones go along): stay, and show them with the error.
        if !carry && self.notes.save_failed() {
            self.tab = crate::Tab::Notes;
            widgets::toast(
                format!("{} stays open: its notes couldn't be saved", self.site_name),
                false,
            );
            return;
        }
        self.remember_site_configs();
        // A read that ended this frame is the old site's: logged first.
        self.collect();
        self.keep_results();
        // SNMP readings are the last site's devices: an address here is
        // another device there. Carried ("What's open now"), they go along
        // with the sweep, map and Results, and a read under way finishes
        // into the new site's Results with them.
        if !carry {
            crate::tools::snmp::reset();
            self.port.reset();
        }
        // A reload asked for here isn't the next site's.
        self.reloading = false;
        site::set_current(to);
        site::touch();
        self.look.site = site::current();
        theme::save(&self.look);
        self.site_name = site::name();
        if carry {
            self.scratch_carried = scratch.map(|d| (d, std::time::Instant::now()));
            // The notes, configs, sweep and live map are this site's now.
            self.notes.rehome(now);
            self.map.switch_site(true);
            self.site_configs.clear();
            // Results too: written to the new site's folder next frame.
            self.log_saved = u64::MAX;
        } else {
            self.export.clear();
            self.sweep.clear_results();
            self.join.clear_others();
            self.load_results();
            // The next site's notes, in the view they were read in.
            let fresh = crate::tools::notes::NotesTool::default();
            let old = std::mem::replace(&mut self.notes, fresh);
            self.notes.keep_view_of(&old);
            // A fresh Notes starts with Autosave on: keep the user's choice.
            self.notes.set_autosave(self.look.notes_autosave);
            self.map.switch_site(false);
            self.site_missing.clear();
            self.site_configs = site::meta().map(|m| m.configs).unwrap_or_default();
            self.reopen_site_configs(ctx);
        }
        let named = site::current().is_some().then(|| self.site_name.clone());
        self.bundle.for_site(named.as_deref());
        self.report.for_site(named.as_deref());
        self.retitle(ctx);
        widgets::toast(format!("{} is open", self.site_name), true);
    }

    /// Whether it's runs (tools, a Full scan's checks, a listen for the
    /// switch port) that keep a site switch waiting, not a read or a pick.
    fn runs_block_switch(&self) -> bool {
        self.any_running() || self.port.running_since().is_some()
    }

    /// Why a site can't be switched now, if it can't: a switch would cut
    /// short a run, a config being read (dropping it from the site's list)
    /// or a Claude Handoff being written.
    pub(crate) fn switch_busy(&self) -> Option<&'static str> {
        // Which port's listen too: it's logged when it ends. It isn't a
        // running test otherwise (it only listens, so Full scan can run).
        if self.runs_block_switch() {
            Some("Stop the running tools first.")
        } else if self.export.is_running() {
            Some("Wait for Config Export to finish reading.")
        } else if self.sweep.importing() {
            // The scan would land in the next site.
            Some("Pick the scan to import, or cancel, first.")
        } else if self.export.picking() {
            // What's picked would open in the next site.
            Some("Pick the files to open, or cancel, first.")
        } else if self.bundle.is_running() {
            Some("Wait for the Claude Handoff to be saved.")
        } else {
            None
        }
    }

    /// Read the open site's configs again from where they are; those not
    /// found stay on its list until Clear map.
    pub(crate) fn reopen_site_configs(&mut self, ctx: &egui::Context) {
        let Some(m) = site::meta() else { return };
        // A config on a network share isn't touched by itself: looking at
        // \\server\share from another client's network asks that network
        // for "server" and offers it this computer's sign-in (and can hang
        // the window on a timeout). Kept on the list, opened by hand.
        let (shared, local): (Vec<PathBuf>, Vec<PathBuf>) =
            m.configs.into_iter().partition(|p| on_a_share(p));
        let (here, gone): (Vec<PathBuf>, Vec<PathBuf>) =
            local.into_iter().partition(|p| p.is_file());
        self.export.reopen(ctx, here);
        if !shared.is_empty() {
            let names: Vec<String> = shared
                .iter()
                .map(|p| crate::tools::export::file_name(p))
                .collect();
            widgets::toast(
                format!(
                    "Not opened by itself, on a network share: {}. Open it from Config Export when you're on that network.",
                    names.join(", ")
                ),
                false,
            );
        }
        if !gone.is_empty() {
            let names: Vec<String> = gone
                .iter()
                .map(|p| crate::tools::export::file_name(p))
                .collect();
            widgets::toast(
                format!(
                    "{} config{} not where {} was: {}. Plug in the drive and switch again, or Clear map to forget {}.",
                    gone.len(),
                    plural(gone.len()),
                    if gone.len() == 1 { "it" } else { "they were" },
                    names.join(", "),
                    if gone.len() == 1 { "it" } else { "them" }
                ),
                false,
            );
        }
        self.site_missing = gone.into_iter().chain(shared).collect();
    }

    /// Once a frame after a carry out of Scratch: each of Scratch's copies
    /// of what was carried (notes, kept values, card notes, Results) is
    /// removed once the open site has its own, or Scratch's isn't there.
    /// A copy whose counterpart doesn't appear within a minute stays
    /// (nothing is lost): an empty keep list, or Results with Keep off.
    pub(crate) fn tidy_scratch(&mut self) {
        let Some((scratch, since)) = self.scratch_carried.clone() else {
            return;
        };
        if since.elapsed() > std::time::Duration::from_secs(60) {
            self.scratch_carried = None;
            return;
        }
        let Some(here) = site::dir().filter(|d| *d != scratch) else {
            self.scratch_carried = None;
            return;
        };
        if !tidy(&scratch, &here) {
            self.scratch_carried = None;
        }
    }

    /// Once a frame: the site remembers the configs open now (and those it
    /// couldn't find), once Config Export has finished reading.
    pub(crate) fn remember_site_configs(&mut self) {
        if self.export.is_running() || site::current().is_none() {
            return;
        }
        // Those it couldn't read stay too: they're tried again next time.
        let mut open = self.export.remembered_paths();
        for p in &self.site_missing {
            if !open.contains(p) {
                open.push(p.clone());
            }
        }
        if open != self.site_configs {
            site::remember_configs(&open);
            self.site_configs = open;
        }
    }

    /// The window's title names the open site.
    pub(crate) fn retitle(&self, ctx: &egui::Context) {
        let title = match site::current() {
            Some(_) => format!("is-alive {VERSION} — {}", self.site_name),
            None => format!("is-alive {VERSION} — network tester"),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// A rename landed: picked up after the dialog (it can't reach the App).
fn self_rename(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("site_renamed"), true));
}

fn renamed(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("site_renamed")))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    /// A long site name is cut with "…" to fit the title bar; a short one
    /// is shown whole.
    #[test]
    fn a_long_site_name_is_cut() {
        use super::short_name;
        assert_eq!(short_name("Acme HQ", 30), "Acme HQ");
        let long = "Contoso Health — Northern District Outpatient Clinic and Lab";
        let s = short_name(long, 30);
        assert!(s.chars().count() <= 30 && s.ends_with('…'));
        assert!(long.starts_with(s.trim_end_matches('…')));
        assert_eq!(short_name("abcdefgh", 1), "abc…");
    }

    #[test]
    fn plurals() {
        assert_eq!(super::plural(1), "");
        assert_eq!(super::plural(2), "s");
    }
}

/// A path on a network share: \\server\share\…, //server/…, or the
/// long form \\?\UNC\server\…. (\\?\C:\… and \\.\… are this computer's.)
fn on_a_share(p: &std::path::Path) -> bool {
    let s = p.as_os_str().to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return rest
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case(r"UNC\"));
    }
    (s.starts_with(r"\\") && !s.starts_with(r"\\.\")) || s.starts_with("//")
}

/// What a carry out of Scratch takes along.
const CARRIED: [&str; 4] = [
    "notes.md",
    "notes-allow.json",
    "map-notes.json",
    "results.json",
];

/// Remove each of Scratch's carried files that `here` now has its own copy
/// of. True while one is still waiting for its copy.
fn tidy(scratch: &std::path::Path, here: &std::path::Path) -> bool {
    let mut left = false;
    for f in CARRIED {
        let old = scratch.join(f);
        if !old.exists() {
            continue;
        }
        if here.join(f).exists() {
            let _ = std::fs::remove_file(&old);
        } else {
            left = true;
        }
    }
    left
}

#[cfg(test)]
mod scratch_and_share_tests {
    use super::*;

    #[test]
    fn network_share_paths() {
        for p in [
            r"\\nas01\it\unifi.unf",
            "//nas01/it/x.exp",
            r"\\?\UNC\nas01\it\x",
            r"\\?\unc\nas01\x",
        ] {
            assert!(on_a_share(std::path::Path::new(p)), "{p}");
        }
        for p in [
            r"C:\Users\tech\x.unf",
            r"\\?\C:\long\x.unf",
            r"\\.\pipe\x",
            "/home/tech/x.unf",
            r"\\?\é",
        ] {
            assert!(!on_a_share(std::path::Path::new(p)), "{p}");
        }
    }

    /// Scratch's copy of a carried file goes once the new site has its own;
    /// one whose copy isn't there yet stays, and is said to be waiting.
    #[test]
    fn scratch_copies_go_once_the_site_has_its_own() {
        let base = std::env::temp_dir().join(format!("is-alive-tidy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (scratch, here) = (base.join("scratch"), base.join("site"));
        std::fs::create_dir_all(&scratch).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        for f in ["notes.md", "map-notes.json", "settings"] {
            std::fs::write(scratch.join(f), "x").unwrap();
        }
        std::fs::write(here.join("notes.md"), "x").unwrap();
        assert!(tidy(&scratch, &here), "map-notes.json is still waiting");
        assert!(!scratch.join("notes.md").exists());
        assert!(scratch.join("map-notes.json").exists());
        std::fs::write(here.join("map-notes.json"), "x").unwrap();
        assert!(!tidy(&scratch, &here));
        assert!(!scratch.join("map-notes.json").exists());
        assert!(scratch.join("settings").exists(), "only what was carried");
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// `name`, or its first `max` characters less one and "…".
fn short_name(name: &str, max: usize) -> String {
    let max = max.max(4);
    if name.chars().count() <= max {
        return name.to_string();
    }
    let mut s: String = name.chars().take(max - 1).collect();
    s = s.trim_end().to_string();
    s.push('…');
    s
}
