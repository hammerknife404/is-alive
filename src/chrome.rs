//! The window's frame around the tabs: the title bar (the site switcher
//! and the open nav row's tools), the status bar (this machine's
//! addresses, Refresh, what's running) and Settings. The nav is in nav.rs.

use crate::job::Job;
use crate::{App, TABS, VERSION, theme, widgets};
use eframe::egui;

/// The title bar's and the status bar's heights. With a tool's run bar
/// they stay under 130 points of a 720-point window (docs/dev/ui-layout.md), and
/// every button in them is `TARGET_H` tall.
const TITLE_H: f32 = 34.0;
const STATUS_H: f32 = 28.0;

/// The margin round a tab's content (main.rs's central panel); the
/// title bar's tool switcher lines up with it.
pub(crate) const CONTENT_MARGIN: i8 = 8;

impl App {
    /// The title bar: the site switcher, then the open nav row's tools.
    pub(crate) fn title_bar(&mut self, ui: &mut egui::Ui) {
        let bar = egui::Panel::top("title")
            .exact_size(TITLE_H)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(4.0);
                    // The window's own title bar names the app: the chip
                    // starts the row, then the open row's tools.
                    self.site_chip(ui);
                    self.tool_strip(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(4.0);
                        if self.look.theme == theme::Theme::Miami
                            && let Some(e) = &self.backdrop.err
                        {
                            ui.label(egui::RichText::new("⚠ backdrop").color(widgets::warn()))
                                .on_hover_text(e.as_str());
                        }
                    });
                });
            });
        theme::top_rule(ui.ctx(), bar.response.rect.bottom(), self.look.moves());
    }

    /// The open nav row's tools, side by side in the title bar: one click
    /// between Ping and Ports. Icons only on a window under 1100 wide.
    fn tool_strip(&mut self, ui: &mut egui::Ui) {
        let g = &crate::nav::GROUPS[crate::nav::group_of(self.tab)];
        if g.tabs.len() < 2 {
            return;
        }
        let names = ui.ctx().content_rect().width() >= crate::nav::OPEN_FROM;
        // Start where the tab's content starts, right of the nav (its
        // width and the content's margin), so the tools sit over the run
        // bar they switch. When the nav is a rail the site chip is wider,
        // so the switcher keeps a small gap after the chip instead.
        let content = ui.ctx().content_rect().left()
            + crate::nav::width(ui.ctx(), self.look.nav)
            + f32::from(CONTENT_MARGIN);
        ui.add_space((content - ui.cursor().min.x).max(10.0));
        let v = ui.visuals().clone();
        egui::Frame::new()
            .fill(v.widgets.inactive.weak_bg_fill.gamma_multiply(0.6))
            .corner_radius(crate::theme::R_CONTROL)
            .inner_margin(egui::Margin::same(2))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for tab in g.tabs {
                    let (_, name, tip) = TABS
                        .iter()
                        .find(|t| t.0 == *tab)
                        .copied()
                        .unwrap_or((*tab, "", ""));
                    let hover = match crate::nav::key_of(*tab) {
                        Some(k) => format!("{name}: {tip}\n\n{k}"),
                        None => format!("{name}: {tip}"),
                    };
                    if strip_button(ui, *tab, name, self.tab == *tab, names)
                        .on_hover_text(hover)
                        .clicked()
                    {
                        self.tab = *tab;
                    }
                }
            });
    }

    /// How the Map tab calls for attention this frame, asking for the
    /// frames its pulse needs. While the window isn't focused the pulse
    /// waits, so it plays when the user comes back.
    pub(crate) fn map_call(&mut self, ui: &egui::Ui) -> Call {
        let (now, focused) = ui.input(|i| (i.time, i.viewport().focused != Some(false)));
        let animate = self.look.moves();
        let call = self.map_call.frame(now, focused, animate);
        if let Call::Glow { left, .. } = call
            && focused
        {
            if animate {
                crate::backdrop::next_frame(ui.ctx());
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        call
    }

    /// The status bar: LAN, gateway and WAN on the left; what's running,
    /// a newer release and the version on the right. Whatever can be
    /// clicked (the port, the domain, Refresh, what's running, Update) is
    /// drawn as a link, the one look for them all.
    pub(crate) fn footer(&mut self, ui: &mut egui::Ui) {
        let frame =
            egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 0));
        egui::Panel::bottom("footer")
            .frame(frame)
            .exact_size(STATUS_H)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let i = &self.info;
                    // Under 1100 the words before the addresses go (their
                    // hovers say them), so a 620-wide window still has room
                    // for what's running on the right. A value that isn't
                    // an address keeps a short word, so it isn't a bare
                    // "?" or "none".
                    let narrow = ui.ctx().content_rect().width() < crate::nav::OPEN_FROM;
                    let item = |w: &str, v: Option<String>| match (v, narrow) {
                        (Some(v), true) => v,
                        (Some(v), false) => format!("{w} {v}"),
                        (None, true) => format!("{w} ?"),
                        (None, false) => format!("{w} unknown"),
                    };
                    // Each address copies bare from its right-click menu.
                    let lan = i.lan.map(|(ip, bits)| format!("{ip}/{bits}"));
                    let r = ui
                        .label(item("LAN", lan.clone()))
                        .on_hover_text("This computer's LAN address");
                    if let Some(v) = &lan {
                        crate::clip::value_menu(&r, v);
                    }
                    ui.separator();
                    let gw = i.gateway.map(|g| g.to_string());
                    let r = ui
                        .label(item("Gateway", gw.clone()))
                        .on_hover_text("Default gateway");
                    if let Some(v) = &gw {
                        crate::clip::value_menu(&r, v);
                    }
                    ui.separator();
                    self.port_item(ui);
                    ui.separator();
                    let i = &self.info;
                    // What the right-hand side will take: measured first, so
                    // the domain gives way to it rather than overlap it.
                    let running = self.running_items();
                    let names: Vec<&str> = running.iter().map(|r| r.0).collect();
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let w = |s: &str| {
                        ui.painter()
                            .layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE)
                            .size()
                            .x
                    };
                    let running_text = match (narrow, running.len()) {
                        (_, 0) => String::new(),
                        (true, n) => format!("{n} running"),
                        (false, _) => format!("{} running", names.join(", ")),
                    };
                    let update = match &self.update {
                        Some(crate::update::Found::Newer(r)) => Some(r.clone()),
                        _ => None,
                    };
                    let update_text = update.as_ref().map(|r| format!("Update: v{}", r.version));
                    let right = w(&format!("v{VERSION}"))
                        + if running_text.is_empty() {
                            0.0
                        } else {
                            w(&running_text) + 30.0
                        }
                        + update_text.as_deref().map_or(0.0, |t| w(t) + 16.0);
                    // The domain this computer is joined to; a click opens its tab.
                    // A long name gives way (…) so WAN and Refresh stay on a
                    // small window; the hover has it whole.
                    let room = (ui.available_width() - 200.0 - right).max(60.0);
                    let domain = status_link(
                        ui,
                        domain_text(&self.join.short(), narrow),
                        "status domain",
                        Some(room),
                    )
                    .on_hover_text(self.join.tip());
                    if domain.clicked() {
                        self.tab = crate::Tab::Join;
                    }
                    ui.separator();
                    let wan = match (i.wan, self.info_job.is_some(), self.wan_asked) {
                        (Some(w), ..) => Some(w.to_string()),
                        (None, true, _) if narrow => Some("WAN …".into()),
                        (None, true, _) => Some("WAN looking up…".into()),
                        (None, false, true) => None,
                        (None, false, false) if narrow => None,
                        (None, false, false) => Some("WAN not looked up".into()),
                    };
                    let r = match wan {
                        Some(w) if w.starts_with("WAN ") => ui.label(w),
                        w => ui.label(item("WAN", w)),
                    };
                    if let Some(w) = i.wan {
                        crate::clip::value_menu(&r, &w.to_string());
                    }
                    r.on_hover_text(if !self.wan_asked && i.wan.is_none() {
                        "Public IP: not looked up yet (Settings turns the lookup on start off). \
                         Refresh or a Full scan looks it up via OpenDNS."
                    } else {
                        "Public IP, looked up via OpenDNS on start (unless Settings turns it off), \
                         on Refresh or a Full scan"
                    });
                    if self.info_job.is_some() {
                        ui.weak("Refresh");
                    } else if status_link(ui, "Refresh".into(), "status refresh", None)
                        .on_hover_text("Re-read LAN, gateway and domain, look up the public IP")
                        .clicked()
                    {
                        self.refresh_info(ui.ctx());
                        self.join.check(ui.ctx(), false);
                    }
                    let mut go = None;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("v{VERSION}"));
                        if let (Some(r), Some(text)) = (&update, update_text) {
                            ui.separator();
                            let link = status_link(ui, text, "status update", None).on_hover_text(
                                format!(
                                    "Version {} is out (this is v{VERSION}). Opens its release \
                                     page; nothing is downloaded.",
                                    r.version
                                ),
                            );
                            if link.clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(&r.url));
                            }
                        }
                        if !running.is_empty() {
                            ui.separator();
                            let one = running.len() == 1;
                            let r = status_link(ui, running_text.clone(), "status running", None)
                                .on_hover_text(if one {
                                    format!("{} running: click to open it", names[0])
                                } else {
                                    format!("{} running: click to open one", names.join(", "))
                                });
                            if one {
                                if r.clicked() {
                                    go = Some(running[0].1);
                                }
                            } else {
                                egui::Popup::menu(&r)
                                    .align(egui::RectAlign::TOP_END)
                                    .show(|ui| {
                                        for (name, to) in &running {
                                            if ui.button(*name).clicked() {
                                                go = Some(*to);
                                            }
                                        }
                                    });
                            }
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.0, widgets::ok());
                        }
                    });
                    match go {
                        Some(Some(tab)) => self.tab = tab,
                        Some(None) => self.bundle.open = true,
                        None => {}
                    }
                });
            });
    }

    /// The status bar's Port item: the switch port this computer was heard
    /// on, or "Which port?"; a click opens Which port, whose Listen hears
    /// the switch's announcement. The bar's whole height is the target.
    fn port_item(&mut self, ui: &mut egui::Ui) {
        let listening = self.port.running_since().is_some();
        if listening {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        let heard = self.info.port.as_ref().filter(|_| !listening);
        let mut text = self.port.bar_text(self.info.port.as_ref());
        // Under 1100 the word goes, as LAN's and Gateway's do.
        if ui.ctx().content_rect().width() < crate::nav::OPEN_FROM
            && let Some(p) = text
                .strip_prefix("Port: ")
                .or_else(|| text.strip_prefix("Port "))
        {
            text = p.to_string();
        }
        let tip = match heard {
            Some(h) => format!(
                "{} (heard via {}{}). Click for VLANs, management address and more, or to listen again.",
                h.n.short(),
                h.via,
                if h.at.is_empty() {
                    String::new()
                } else {
                    format!(", {}", h.at)
                }
            ),
            None => crate::tools::whichport::TIP.to_string(),
        };
        let r = status_link(ui, text, "status port", None).on_hover_text(tip);
        if let Some(p) = heard.and_then(|h| h.n.port.clone()) {
            crate::clip::value_menu(&r, &p);
        }
        if self.port.shots_open {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&r));
        }
        let lan = self.info.lan.map(|(ip, _)| ip);
        let known = self.info.port.clone();
        egui::Popup::from_toggle_button_response(&r)
            .align(egui::RectAlign::TOP_START)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let top = ui.cursor().min;
                self.port.ui(ui, lan, known.as_ref());
                // A × at the right of its title line, as Settings and Help
                // have.
                let at = egui::Rect::from_min_size(
                    egui::pos2(ui.min_rect().right() - 22.0, top.y - 2.0),
                    egui::vec2(22.0, 22.0),
                );
                if ui
                    .put(at, |ui: &mut egui::Ui| {
                        crate::inspector::icon_button(ui, "×", "Close (Esc)")
                    })
                    .clicked()
                {
                    ui.close();
                }
            });
    }

    /// What's running now, for the status bar: each tool's name and its
    /// tab (none for the Claude Handoff, whose window it opens).
    fn running_items(&self) -> Vec<(&'static str, Option<crate::Tab>)> {
        let mut items: Vec<(&'static str, Option<crate::Tab>)> = TABS
            .iter()
            .filter(|(tab, ..)| self.tab_running(*tab))
            .map(|t| (t.1, Some(t.0)))
            .collect();
        if self.bundle.is_running() {
            items.push(("Claude Handoff", None));
        }
        items
    }

    /// Settings, opened from the nav: appearance, the network, the Map and
    /// where the app keeps its files.
    pub(crate) fn settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(320.0);
        // General first: where files go, what the app sends on start.
        // How it looks comes after.
        self.files_settings(ui);
        ui.separator();
        ui.label(egui::RichText::new("Network").strong());
        if widgets::tick(
            ui,
            true,
            egui::Checkbox::new(
                &mut self.look.wan_on_start,
                "Look up the public IP on start",
            ),
        )
        .on_hover_text(
            "One DNS query to OpenDNS when the app opens, for the WAN address in the \
             status bar. Off, nothing leaves this machine until you run something (Refresh \
             or a Full scan look it up).",
        )
        .changed()
        {
            theme::save(&self.look);
        }
        ui.horizontal(|ui| {
            if widgets::tick(
                ui,
                true,
                egui::Checkbox::new(
                    &mut self.look.updates_on_start,
                    "Check for updates on start",
                ),
            )
            .on_hover_text(
                "Asks GitHub for the latest release when the app opens (one HTTPS \
                     request). A newer one shows in the status bar with a link; nothing is \
                     downloaded.",
            )
            .changed()
            {
                theme::save(&self.look);
            }
            if ui
                .add_enabled(
                    self.update_job.is_none(),
                    framed(ui, egui::Button::new("Check now")),
                )
                .clicked()
            {
                self.check_updates(ui.ctx(), true);
            }
        });
        match (&self.update, self.update_job.is_some()) {
            (_, true) => {
                ui.weak("Checking…");
            }
            (Some(crate::update::Found::Newer(r)), _) => {
                ui.hyperlink_to(
                    format!("Version {} is out: open the release page", r.version),
                    &r.url,
                );
            }
            (Some(crate::update::Found::UpToDate), _) => {
                ui.weak(format!("Up to date (v{VERSION})"));
            }
            (Some(crate::update::Found::Failed(e)), _) => {
                ui.weak(format!("Couldn't check: {e}"));
            }
            (None, false) => {}
        }
        ui.separator();
        ui.label(egui::RichText::new("Notes").strong());
        ui.horizontal(|ui| {
            ui.label("Font");
            crate::tools::notes::font_menus(ui, &mut self.look);
        });
        ui.separator();
        ui.label(egui::RichText::new("Map").strong());
        if widgets::tick(
            ui,
            true,
            egui::Checkbox::new(&mut self.look.map_note, "Show the accuracy note"),
        )
        .on_hover_text("The note over the Map on how to get an accurate one")
        .changed()
        {
            theme::save(&self.look);
        }
        ui.separator();
        match theme::appearance(ui, &mut self.look, self.backdrop.on_gpu()) {
            Some(theme::MenuAction::Changed) => {
                theme::apply(ui.ctx(), self.look.theme);
                theme::save(&self.look);
            }
            Some(theme::MenuAction::PickImage) if self.pick_image.is_none() => {
                self.pick_image = Some(Job::spawn(ui.ctx(), |tx| {
                    tx.send(
                        rfd::FileDialog::new()
                            .set_title("Miami backdrop")
                            .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                            .pick_file(),
                    )
                }));
            }
            _ => {}
        }
        ui.separator();
        // Read (and unpacked) only while Settings is open.
        let (date, prefixes) = crate::net::mac::table();
        ui.weak(format!("MAC vendor table: {date} ({prefixes} prefixes)"))
            .on_hover_text(
                "The list of hardware makers that names a device's vendor from its MAC, \
                 built into the app and refreshed with each release. A device made by a \
                 company registered since then shows no vendor",
            );
        if let Some(dir) = theme::data_dir() {
            if theme::is_portable() {
                ui.weak("Portable: everything is kept beside the program, in")
                    .on_hover_text(
                        "A folder named is-alive-data sits beside the program, so settings, \
                         sites, notes, maps and runs go there and nothing goes in this \
                         computer's profile. Remove the folder to go back to the profile",
                    );
            } else {
                ui.weak("Settings, sites, notes, maps and runs are kept in")
                    .on_hover_text(format!(
                        "To carry them with the program (a USB stick), make a folder named \
                         {} beside it before starting: everything then goes there instead",
                        theme::PORTABLE
                    ));
            }
            ui.label(
                egui::RichText::new(dir.display().to_string())
                    .monospace()
                    .small(),
            );
            if ui
                .add(framed(
                    ui,
                    egui::Button::new(
                        egui::RichText::new("Remove everything is-alive saved…")
                            .color(widgets::bad()),
                    ),
                ))
                .on_hover_text(
                    "For a client's computer you're done with: lists what's in that folder, \
                     and on your say-so removes it all and closes is-alive. Files you saved \
                     elsewhere with Save… stay",
                )
                .clicked()
            {
                self.remove_ask = Some(theme::kept_in(&dir));
                ui.close();
            }
        }
    }
}

impl crate::App {
    /// Settings › Files: where Save… dialogs start, and a folder for each
    /// site in it.
    fn files_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Files").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Save to");
            match &self.look.save_dir {
                Some(d) => {
                    let gone = !d.is_dir();
                    let text = egui::RichText::new(d.display().to_string())
                        .monospace()
                        .small();
                    let r = ui.add(egui::Label::new(if gone {
                        text.color(widgets::warn())
                    } else {
                        text
                    }));
                    if gone {
                        r.on_hover_text(
                            "Not there now (an unplugged drive?): saves start where the system's \
                             dialog does until it's back",
                        );
                    }
                }
                None => {
                    ui.weak("not chosen yet: the first Save… asks");
                }
            }
        });
        ui.horizontal(|ui| {
            let picking = self.pick_save_dir.is_some();
            if ui
                .add_enabled(
                    !picking,
                    framed(
                        ui,
                        egui::Button::new("Choose folder…").min_size(egui::vec2(0.0, 28.0)),
                    ),
                )
                .on_hover_text("The folder every Save… and Export starts in")
                .clicked()
            {
                let start = self.look.save_dir.clone();
                self.pick_save_dir = Some(Job::spawn(ui.ctx(), move |tx| {
                    let d = rfd::FileDialog::new().set_title("Save files to");
                    let d = match start.filter(|s| s.is_dir()) {
                        Some(s) => d.set_directory(s),
                        None => d,
                    };
                    tx.send(d.pick_folder())
                }));
            }
            if self.look.save_dir.is_some()
                && ui
                    .add(framed(
                        ui,
                        egui::Button::new("Reset").min_size(egui::vec2(0.0, 28.0)),
                    ))
                    .on_hover_text("Forget this folder: the next Save… asks where again")
                    .clicked()
            {
                self.look.save_dir = None;
                self.save_dir_changed();
            }
        });
        let mut by_site = self.look.save_by_site;
        if widgets::tick(
            ui,
            self.look.save_dir.is_some(),
            egui::Checkbox::new(&mut by_site, "A folder for each site"),
        )
        .on_hover_text(
            "Inside it, a folder named after the open site (made on the first save), so \
                 each client's files stay together. Scratch saves straight into the folder",
        )
        .changed()
        {
            self.look.save_by_site = by_site;
            self.save_dir_changed();
        }
        ui.weak(
            "Save…, Export, Save as, the Site report and the Claude Handoff start there; you can \
             still pick another folder each time.",
        );
    }

    /// The save folder changed: kept, and used from the next save.
    pub(crate) fn save_dir_changed(&mut self) {
        widgets::set_save_dir(self.look.save_dir.clone(), self.look.save_by_site);
        theme::save(&self.look);
    }
}

/// A button inside a menu drawn as the app's other buttons are: menus make
/// buttons frameless and see-through, so a real button there reads as text.
/// One tool in the title bar's switcher: its icon in its colour, and its
/// name when there's room. 28 high, a trackpad's target.
fn strip_button(
    ui: &mut egui::Ui,
    tab: crate::Tab,
    name: &str,
    on: bool,
    names: bool,
) -> egui::Response {
    let font = egui::FontId::proportional(theme::BODY);
    let text = names.then(|| {
        ui.painter()
            .layout_no_wrap(name.to_string(), font.clone(), egui::Color32::WHITE)
    });
    let w = 10.0 + 18.0 + text.as_ref().map_or(0.0, |t| 8.0 + t.size().x) + 10.0;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, theme::TARGET_H), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, name));
    let v = ui.visuals();
    let accent = theme::accent();
    let fill = if on {
        accent.gamma_multiply(0.2)
    } else if r.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    let p = ui.painter();
    p.rect_filled(rect, crate::theme::R_CONTROL, fill);
    focus_ring(ui, &r, rect);
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 10.0 + 9.0, rect.center().y),
        egui::Vec2::splat(18.0),
    );
    crate::icons::paint(
        p,
        icon,
        crate::nav::icon(tab),
        crate::nav::tint(tab, theme::current()),
    );
    if names {
        let colour = if on {
            accent
        } else if r.hovered() {
            v.strong_text_color()
        } else {
            v.text_color()
        };
        p.text(
            egui::pos2(icon.right() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            font,
            colour,
        );
    }
    r
}

/// What the status bar says of the domain: "Domain corp.example.com"; under
/// 1100 wide, the name alone, or a short state ("no domain", "Domain ?").
fn domain_text(short: &str, narrow: bool) -> String {
    match short {
        _ if !narrow => format!("Domain {short}"),
        "none" | "none (registered)" => "no domain".into(),
        "unknown" | "not checked" => "Domain ?".into(),
        "checking…" => "Domain …".into(),
        _ => short.into(),
    }
}

/// A clickable item in the status bar: link-coloured text, underlined
/// under the pointer, the bar's whole height its target, ringed when
/// reached with Tab. `room`: the widest it goes, cut with … past that.
fn status_link(ui: &mut egui::Ui, text: String, id: &str, room: Option<f32>) -> egui::Response {
    let bar = ui.max_rect();
    let colour = ui.visuals().hyperlink_color;
    let label = egui::Label::new(egui::RichText::new(text).color(colour))
        .selectable(false)
        .truncate();
    let label = match room {
        Some(w) => {
            ui.allocate_ui(egui::vec2(w, ui.available_height()), |ui| ui.add(label))
                .inner
        }
        None => ui.add(label),
    };
    let hit = egui::Rect::from_x_y_ranges(label.rect.x_range(), bar.y_range());
    let r = ui
        .interact(hit, ui.id().with(id), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.hovered() {
        ui.painter().hline(
            label.rect.x_range(),
            label.rect.bottom(),
            egui::Stroke::new(1.0, colour),
        );
    }
    focus_ring(ui, &r, hit.expand2(egui::vec2(3.0, -2.0)));
    r
}

/// Reached with Tab: ringed, as egui rings its own widgets and the nav
/// rings its rows.
fn focus_ring(ui: &egui::Ui, r: &egui::Response, rect: egui::Rect) {
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            crate::theme::R_CONTROL,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
}

fn framed<'a>(ui: &egui::Ui, b: egui::Button<'a>) -> egui::Button<'a> {
    let fill = ui
        .ctx()
        .global_style()
        .visuals
        .widgets
        .inactive
        .weak_bg_fill;
    b.frame(true).fill(fill)
}

/// Seconds the Map tab pulses for after a full scan (five slow pulses);
/// with Animate off it lights up, still, for a moment instead.
const PULSE_SECS: f64 = 6.0;
const PULSES: f64 = 5.0;
const STILL_SECS: f64 = 2.5;

/// The Map tab calling for attention once a full scan is done: it glows in
/// the accent colour for a few seconds, then keeps a ring until it's opened.
#[derive(Default)]
pub(crate) struct MapCall {
    since: Option<f64>,
    /// The glow is waiting for the window to be focused again.
    held: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Call {
    Off,
    /// `glow` 0–1 now, for `left` seconds more.
    Glow {
        glow: f32,
        left: f64,
    },
    Ring,
}

impl MapCall {
    /// A full scan finished at `now`; nothing to show if the Map is open.
    pub(crate) fn start(&mut self, now: f64, on_map: bool) {
        self.since = (!on_map).then_some(now);
        self.held = false;
    }

    /// The Map tab is open (or another scan began): the call is answered.
    pub(crate) fn seen(&mut self) {
        self.since = None;
        self.held = false;
    }

    /// This frame's call. While the window isn't focused the glow waits,
    /// however long that is, and plays from the top on the first frame back.
    fn frame(&mut self, now: f64, focused: bool, animate: bool) -> Call {
        if let Some(s) = &mut self.since
            && (self.held || !focused && now - *s < glow_secs(animate))
        {
            *s = now;
            self.held = !focused;
        }
        self.call(now, animate)
    }

    fn call(&self, now: f64, animate: bool) -> Call {
        let Some(since) = self.since else {
            return Call::Off;
        };
        let t = (now - since).max(0.0);
        let left = glow_secs(animate) - t;
        if left <= 0.0 {
            return Call::Ring;
        }
        let glow = if animate {
            let turns = t / PULSE_SECS * PULSES;
            (0.5 - 0.5 * (turns * std::f64::consts::TAU).cos()) as f32
        } else {
            1.0
        };
        Call::Glow { glow, left }
    }
}

fn glow_secs(animate: bool) -> f64 {
    if animate { PULSE_SECS } else { STILL_SECS }
}

/// The Map's nav row lit in the accent colour, `glow` 0–1: a strong fill
/// and edge, and a halo spreading a few points past the row, so it's seen
/// from the corner of the eye across the window.
pub(crate) fn map_glow(p: &egui::Painter, r: egui::Rect, glow: f32) {
    if glow <= 0.0 {
        return;
    }
    let accent = theme::accent();
    // The halo: wider and fainter, ring by ring. Over whatever is beside
    // the row, so not clipped to it.
    let halo = p.with_clip_rect(r.expand(GLOW_HALO + 1.0));
    for k in (1..=GLOW_RINGS).rev() {
        let out = GLOW_HALO * k as f32 / GLOW_RINGS as f32;
        halo.add(egui::epaint::RectShape::stroke(
            r.expand(out),
            6.0 + out,
            egui::Stroke::new(
                GLOW_HALO / GLOW_RINGS as f32 + 0.5,
                accent.gamma_multiply(glow_ring(k) * glow),
            ),
            egui::StrokeKind::Middle,
        ));
    }
    p.add(egui::epaint::RectShape::new(
        r,
        6.0,
        accent.gamma_multiply(GLOW_FILL * glow),
        egui::Stroke::new(2.0, accent.gamma_multiply(glow)),
        egui::StrokeKind::Inside,
    ));
}

/// How strong the glow's fill is at its brightest, how far its halo
/// reaches past the row in points, and in how many rings.
const GLOW_FILL: f32 = 0.55;
const GLOW_HALO: f32 = 6.0;
const GLOW_RINGS: usize = 4;

/// How strong halo ring `k` (1 the innermost) is at full glow.
fn glow_ring(k: usize) -> f32 {
    0.4 * (1.0 - (k as f32 - 1.0) / GLOW_RINGS as f32).powi(2)
}

/// A small ring at the top-right corner of `r` (the Map's icon) until the
/// Map is opened: hollow, so it isn't read as a running job's dot.
pub(crate) fn map_ring(p: &egui::Painter, r: egui::Rect) {
    p.circle_stroke(
        egui::pos2(r.right() - 1.0, r.top() + 1.0),
        3.0,
        egui::Stroke::new(1.5, theme::accent()),
    );
}

/// Text that reads on a fill of `colour`: near-black or white, whichever
/// contrasts more (WCAG relative luminance).
pub(crate) fn on(colour: egui::Color32) -> egui::Color32 {
    let dark = egui::Color32::from_rgb(0x10, 0x12, 0x16);
    if contrast(colour, dark) >= contrast(colour, egui::Color32::WHITE) {
        dark
    } else {
        egui::Color32::WHITE
    }
}

fn luminance(c: egui::Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio between two colours, 1 to 21.
pub(crate) fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Map's glow after a full scan is strong at its heart and fades
    /// outward: each ring of its halo fainter than the one inside it, the
    /// outermost still there to be seen.
    #[test]
    fn the_maps_glow_fades_outward_from_a_strong_heart() {
        let rings: Vec<f32> = (1..=GLOW_RINGS).map(glow_ring).collect();
        assert!(rings.windows(2).all(|w| w[1] < w[0]), "{rings:?}");
        assert!(rings[0] < GLOW_FILL && *rings.last().unwrap() > 0.01);
    }

    #[test]
    fn full_scan_text_reads_on_every_themes_accent() {
        for t in theme::Theme::ALL {
            let a = theme::accent_for(t);
            assert!(
                contrast(a, on(a)) >= 4.5,
                "{t:?}: {:.2}",
                contrast(a, on(a))
            );
        }
    }

    #[test]
    fn map_tab_glows_then_keeps_a_ring_until_opened() {
        let mut m = MapCall::default();
        assert_eq!(m.call(0.0, true), Call::Off);
        m.start(10.0, false);
        // Three pulses: dark at the start and between, bright in between.
        let glow = |m: &MapCall, t: f64| match m.call(10.0 + t, true) {
            Call::Glow { glow, .. } => glow,
            c => panic!("{c:?} at {t}"),
        };
        assert!(glow(&m, 0.0) < 0.01);
        assert!(glow(&m, 0.6) > 0.99);
        assert!(glow(&m, 1.2) < 0.01);
        assert!(glow(&m, 3.0) > 0.99);
        assert_eq!(m.call(10.01 + PULSE_SECS, true), Call::Ring);
        assert_eq!(m.call(500.0, true), Call::Ring);
        m.seen();
        assert_eq!(m.call(500.0, true), Call::Off);
    }

    #[test]
    fn map_tab_still_and_short_without_animation() {
        let mut m = MapCall::default();
        m.start(0.0, false);
        assert!(matches!(m.call(0.2, false), Call::Glow { glow: 1.0, .. }));
        assert_eq!(m.call(STILL_SECS + 0.01, false), Call::Ring);
    }

    #[test]
    fn map_tab_open_or_unwatched() {
        let mut m = MapCall::default();
        // Already on the Map: nothing to point at.
        m.start(0.0, true);
        assert_eq!(m.call(0.5, true), Call::Off);
        // Window in the background: the glow waits for the user.
        m.start(0.0, false);
        m.frame(0.0, false, true);
        m.frame(3.0, false, true);
        assert!(matches!(m.frame(3.6, true, true), Call::Glow { .. }));
        assert!(matches!(m.frame(4.2, true, true), Call::Glow { glow, .. } if glow > 0.99));
        // Once it's played, the ring just stays.
        m.frame(40.0, false, true);
        assert_eq!(m.frame(40.0, true, true), Call::Ring);
    }

    #[test]
    fn map_tab_glows_when_the_user_is_back_however_long_away() {
        // Nothing draws while the window idles in the background: one frame
        // as the scan ends, the next when the user comes back.
        for animate in [true, false] {
            let mut m = MapCall::default();
            m.start(100.0, false);
            m.frame(100.0, false, animate);
            assert!(matches!(m.frame(160.0, true, animate), Call::Glow { .. }));
            assert!(matches!(m.frame(161.0, true, animate), Call::Glow { .. }));
            assert_eq!(m.frame(170.0, true, animate), Call::Ring);
        }
        // Back after the call had played: just the ring.
        let mut m = MapCall::default();
        m.start(0.0, false);
        m.frame(0.0, true, true);
        m.frame(10.0, false, true);
        assert_eq!(m.frame(60.0, true, true), Call::Ring);
    }
}
