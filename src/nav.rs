//! The nav down the window's left side: every tool, then Settings and Help
//! at its foot. Open (icons and names) by default, on every tab; an icon
//! rail only on a window too narrow for it. The fold button pins it open
//! or folded. Each tool's icon has its own colour from the theme.

use crate::chrome::{Call, map_glow, map_ring};
use crate::icons::{self, Icon};
use crate::{App, TABS, Tab, tab_key, theme, widgets};
use eframe::egui::{self, Align2, FontId, Rect, Sense, Vec2, vec2};

/// The nav's width open, and as a rail.
pub const OPEN: f32 = 216.0;
pub const RAIL: f32 = 56.0;
/// Below this window width the nav folds to the rail on its own: the
/// window where panels float over the content (docs/dev/ui-layout.md), 620 at the least.
pub const OPEN_FROM: f32 = 1100.0;

/// From this window width up, panels dock beside the content (inspector
/// 360, the Map's side panel flush); below it the inspector narrows or
/// floats. Breakpoints (docs/dev/ui-layout.md): 1440 and 1100 (`OPEN_FROM`).
pub const WIDE_FROM: f32 = 1440.0;

/// Whether the nav is open: what the user pinned, or else open on any
/// window at least `OPEN_FROM` wide (the app opens at 1120), the Map too.
pub fn open(width: f32, pinned: Option<bool>) -> bool {
    pinned.unwrap_or(width >= OPEN_FROM)
}

/// What the fold button pins: the other state, or nothing (back to
/// following the window) when that's what the window would pick anyway.
pub fn toggled(width: f32, pinned: Option<bool>) -> Option<bool> {
    let want = !open(width, pinned);
    (want != open(width, None)).then_some(want)
}

/// The tools in the order of their icons' hues around the colour wheel,
/// a thirteenth of a turn apart. Neighbours in the nav are far apart
/// here, and the old favourites keep their colour: Ping green, Lookup
/// blue, Sweep orange.
const WHEEL: [Tab; 13] = [
    Tab::Results,
    Tab::Export,
    Tab::Sweep,
    Tab::Ports,
    Tab::Notes,
    Tab::Ping,
    Tab::Map,
    Tab::Trace,
    Tab::Calc,
    Tab::Dns,
    Tab::Join,
    Tab::Advanced,
    Tab::Speed,
];

/// A tool's icon colour: its own in every theme, no two tools sharing
/// one. Each has its own hue, as light and as strong as the theme's Map
/// colours so it belongs to the theme, and every other one a tone lighter
/// so two hues side by side on the wheel still differ. Kept clear of the
/// panel it's drawn on.
pub fn tint(tab: Tab, theme: theme::Theme) -> egui::Color32 {
    use crate::map::{Zone, colours};
    // How light and how colourful this theme's role colours are.
    let roles = [
        Zone::Gateway,
        Zone::Switch,
        Zone::Wireless,
        Zone::Gear,
        Zone::Server,
        Zone::Device,
    ]
    .map(|z| colours::oklab(z.colour_in(theme)));
    let n = roles.len() as f32;
    let light = roles.iter().map(|c| c[0]).sum::<f32>() / n;
    let chroma = roles.iter().map(|c| c[1].hypot(c[2])).sum::<f32>() / n;
    let k = WHEEL.iter().position(|t| *t == tab).unwrap_or(0);
    let hue = (5.0 + 360.0 / WHEEL.len() as f32 * k as f32).to_radians();
    // Thirteen is odd: the last on the wheel sits between the two tones,
    // so it differs from the first as well as from the one before it.
    let tone = match k {
        k if k + 1 == WHEEL.len() => 0.0,
        k if k % 2 == 0 => TONE,
        _ => -TONE,
    };
    // Not so light (Blueprint's pastels) that no colour is left in it.
    let l = light.clamp(0.5, 0.78) + tone;
    // Less chroma until it's a colour a screen can show.
    let mut c = chroma.max(0.11);
    let rgb = loop {
        if let Some(rgb) = colours::from_oklab([l, c * hue.cos(), c * hue.sin()]) {
            break rgb;
        }
        c *= 0.9;
        if c < 0.01 {
            break [128; 3];
        }
    };
    let [r, g, b] = rgb;
    colours::legible(egui::Color32::from_rgb(r, g, b), theme::panel_of(theme))
}

/// How much lighter or darker (OKLab) every other icon on the wheel is.
const TONE: f32 = 0.06;

pub fn icon(tab: Tab) -> Icon {
    match tab {
        Tab::Ping => Icon::Ping,
        Tab::Ports => Icon::Ports,
        Tab::Trace => Icon::Trace,
        Tab::Sweep => Icon::Sweep,
        Tab::Dns => Icon::Lookup,
        Tab::Advanced => Icon::Domains,
        Tab::Export => Icon::Configs,
        Tab::Map => Icon::Map,
        Tab::Notes => Icon::Notes,
        Tab::Speed => Icon::Speed,
        Tab::Calc => Icon::Calc,
        Tab::Join => Icon::Join,
        Tab::Results => Icon::Results,
    }
}

/// A row of the nav: the tools it holds, switched between in the title bar.
pub struct Group {
    pub name: &'static str,
    pub tip: &'static str,
    pub tabs: &'static [Tab],
}

/// The nav's rows. Every tool is in exactly one; a row with more than one
/// shows its tools in the title bar, and opens on the one last used.
pub const GROUPS: &[Group] = &[
    Group {
        name: "Connectivity",
        tip: "is it up, and is the line good",
        tabs: &[Tab::Ping, Tab::Ports, Tab::Trace, Tab::Speed],
    },
    Group {
        name: "Discover",
        tip: "what's on the network: the devices on the LAN, and firewall and controller configs",
        tabs: &[Tab::Sweep, Tab::Export],
    },
    Group {
        name: "DNS & mail",
        tip: "DNS records and WHOIS, and a domain's mail health",
        tabs: &[Tab::Dns, Tab::Advanced],
    },
    Group {
        name: "Map",
        tip: "network map from the sweep, configs or a /mapnetwork map. Drag to pan, scroll to zoom.",
        tabs: &[Tab::Map],
    },
    Group {
        name: "Notes & results",
        tip: "the visit's notes, and every finished run",
        tabs: &[Tab::Notes, Tab::Results],
    },
    Group {
        name: "Utilities",
        tip: "subnet calculator, and how this computer is joined to a domain",
        tabs: &[Tab::Calc, Tab::Join],
    },
];

/// The nav row `tab` is in.
pub fn group_of(tab: Tab) -> usize {
    GROUPS
        .iter()
        .position(|g| g.tabs.contains(&tab))
        .unwrap_or(0)
}

/// Each row's tool to open: its first, until another is used.
pub fn first_tools() -> [Tab; 6] {
    std::array::from_fn(|i| GROUPS[i].tabs[0])
}

/// A line above the rows that start a part of the nav.
fn starts_group(i: usize) -> bool {
    matches!(GROUPS[i].name, "Map" | "Utilities")
}

/// Height of one row: taller as a rail, where it's a square button.
fn row_height(open: bool) -> f32 {
    if open { 32.0 } else { 36.0 }
}

/// The icon's side: a touch over the text's height, to find a tool at a glance.
const ICON: f32 = 20.0;

/// What a nav row looks like this frame.
struct Row<'a> {
    icon: Icon,
    label: &'a str,
    /// The tool's own colour for its icon; None (Settings, Help, Fold)
    /// draws it as the text.
    tint: Option<egui::Color32>,
    on: bool,
    /// The row's job is running: a pulsing dot.
    running: bool,
    /// The Map calling after a full scan: 0–1 glow, and the ring.
    glow: f32,
    ring: bool,
    /// Can't be used now (Full scan while tools run): drawn faint.
    dim: bool,
    /// A tool, picked like a tab; else an action (Full scan, Help…).
    tool: bool,
}

/// The nav's width this frame, gliding as it opens or folds. The title
/// bar asks too, to line its tool switcher up with the content.
pub fn width(ctx: &egui::Context, pinned: Option<bool>) -> f32 {
    let is_open = open(ctx.content_rect().width(), pinned);
    theme::glide(
        ctx,
        egui::Id::new("nav_width"),
        if is_open { OPEN } else { RAIL },
        theme::SLOW,
    )
}

impl App {
    /// The nav panel, left of everything but the title and status bars.
    pub(crate) fn nav(&mut self, ui: &mut egui::Ui) {
        let window = ui.ctx().content_rect().width();
        let is_open = open(window, self.look.nav);
        let w = width(ui.ctx(), self.look.nav);
        let labels = w > (OPEN + RAIL) / 2.0;
        let visuals = ui.visuals().clone();
        let frame = egui::Frame::side_top_panel(ui.style())
            .fill(visuals.panel_fill)
            .inner_margin(egui::Margin::symmetric(8, 8));
        egui::Panel::left("nav")
            .exact_size(w)
            .resizable(false)
            .frame(frame)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let call = self.map_call(ui);
                let mut dots = Vec::new();
                // VISIT and TOOLS scroll together, with no bar, when the
                // window is too short for them all (620 × 400 at the least):
                // Settings, Help and the fold button below stay put, and a
                // strip of its own under the rows says there are more.
                let row = row_height(labels) + 2.0;
                let foot = 3.0 * row + 11.0;
                let id = egui::Id::new("nav rows");
                let content = ui.data(|d| d.get_temp::<f32>(id.with("content")));
                let avail = ui.available_height() - foot;
                let strip = if content.is_some_and(|c| c > avail + 1.0) {
                    MORE_H
                } else {
                    0.0
                };
                let room = (avail - strip).max(row);
                // The lit row is brought into view when the tab changes
                // (Ctrl+digit, a jump from another tool) or the nav first draws.
                let moved = ui.data(|d| d.get_temp::<Tab>(id.with("lit"))) != Some(self.tab);
                ui.data_mut(|d| d.insert_temp(id.with("lit"), self.tab));
                let rows = egui::ScrollArea::vertical()
                    .id_salt(id)
                    .max_height(room)
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        self.visit_actions(ui, labels);
                        if labels {
                            heading(ui, "TOOLS");
                        } else {
                            separator(ui);
                        }
                        for (i, g) in GROUPS.iter().enumerate() {
                            if starts_group(i) {
                                separator(ui);
                            }
                            let lead = g.tabs[0];
                            let has_map = g.tabs.contains(&Tab::Map);
                            let (glow, ring) = match call {
                                Call::Glow { glow, .. } if has_map => (glow, true),
                                Call::Ring if has_map => (0.0, true),
                                _ => (0.0, false),
                            };
                            let row = Row {
                                icon: icon(lead),
                                label: g.name,
                                tint: Some(tint(lead, theme::current())),
                                on: g.tabs.contains(&self.tab),
                                running: g.tabs.iter().any(|t| self.tab_running(*t)),
                                glow,
                                ring,
                                dim: false,
                                tool: true,
                            };
                            let keys: Vec<String> = g
                                .tabs
                                .iter()
                                .map(|t| match key_of(*t) {
                                    Some(k) => format!("{}  {k}", name_of(*t)),
                                    None => name_of(*t).to_string(),
                                })
                                .collect();
                            let r = nav_row(ui, &row, labels).on_hover_text(format!(
                                "{}: {}\n\n{}",
                                g.name,
                                g.tip,
                                keys.join("\n")
                            ));
                            if r.clicked() {
                                self.tab = self.group_last[i];
                            }
                            if row.on && moved {
                                r.scroll_to_me(None);
                            }
                            if row.running {
                                dots.push((r.rect, labels));
                            }
                        }
                        running_dots(ui, &dots);
                    });
                ui.data_mut(|d| d.insert_temp(id.with("content"), rows.content_size.y));
                if strip > 0.0 {
                    more_below(ui, &rows);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let fold = Row {
                        icon: if is_open { Icon::Fold } else { Icon::Unfold },
                        label: if is_open { "Fold" } else { "Open" },
                        tint: None,
                        on: false,
                        running: false,
                        glow: 0.0,
                        ring: false,
                        dim: false,
                        tool: false,
                    };
                    let fold_tip = if self.look.nav.is_some() {
                        "Fold or open the nav. It stays as you leave it; open or fold it back the way the window \
                         would have it to let it follow the window's width again."
                    } else {
                        "Fold or open the nav. Now it follows the window: open from 1100 points wide, \
                         folded below that."
                    };
                    if nav_row(ui, &fold, labels).on_hover_text(fold_tip).clicked() {
                        self.look.nav = toggled(window, self.look.nav);
                        theme::save(&self.look);
                    }
                    // Lit while its menu is open, as a tool's row is while
                    // it's on screen (the row's id is the next one given).
                    let popup_open =
                        |ui: &egui::Ui| egui::Popup::is_id_open(ui.ctx(), ui.next_auto_id().with("popup"));
                    let help = Row {
                        icon: Icon::Help,
                        label: "Help",
                        tint: None,
                        on: popup_open(ui),
                        running: false,
                        glow: 0.0,
                        ring: false,
                        dim: false,
                        tool: false,
                    };
                    let help = nav_row(ui, &help, labels).on_hover_text(
                        "The manual (built in, works offline), the wiki, release notes and where \
                         to report a problem. F1 opens this tab's chapter.",
                    );
                    self.help_menu(ui, &help);
                    let settings = Row {
                        icon: Icon::Settings,
                        label: "Settings",
                        tint: None,
                        on: popup_open(ui),
                        running: false,
                        glow: 0.0,
                        ring: false,
                        dim: false,
                        tool: false,
                    };
                    let settings = nav_row(ui, &settings, labels)
                        .on_hover_text(format!("Settings · {} theme", self.look.theme.name()));
                    self.settings_menu(ui, &settings);
                    separator(ui);
                });
            });
    }

    /// The visit's three actions at the top of the nav: Full scan, Claude
    /// Handoff and Site report.
    fn visit_actions(&mut self, ui: &mut egui::Ui, labels: bool) {
        if labels {
            heading(ui, "VISIT");
        }
        let busy = self.any_running();
        let scan = Row {
            icon: Icon::Scan,
            label: "Full scan",
            tint: Some(theme::accent()),
            on: false,
            running: false,
            glow: 0.0,
            ring: false,
            dim: busy,
            tool: false,
        };
        let tip = if busy {
            "Wait for running tools to finish (or stop them) to run a Full scan"
        } else {
            crate::FULL_SCAN_TIP
        };
        if nav_row(ui, &scan, labels).on_hover_text(tip).clicked() && !busy {
            self.full_scan(ui.ctx());
        }
        let bundle = Row {
            icon: Icon::Bundle,
            label: "Claude Handoff",
            tint: None,
            on: self.bundle.open,
            running: false,
            glow: 0.0,
            ring: false,
            dim: false,
            tool: false,
        };
        if nav_row(ui, &bundle, labels)
            .on_hover_text(
                "Claude Handoff: step by step, what Claude needs from this visit, in one zip \
                 for /unifidump and /mapnetwork, with the prompt to paste",
            )
            .clicked()
        {
            self.bundle.open = !self.bundle.open;
        }
        let report = Row {
            icon: Icon::Report,
            label: "Site report",
            tint: None,
            on: self.report.open,
            running: false,
            glow: 0.0,
            ring: false,
            dim: false,
            tool: false,
        };
        if nav_row(ui, &report, labels)
            .on_hover_text(
                "Site report: one web page documenting the visit (the map, findings, every \
                 device and the notes). Opens in any browser; prints to PDF.",
            )
            .clicked()
        {
            self.report.open = !self.report.open;
        }
    }

    /// Help's menu, opening to the right of its nav row.
    fn help_menu(&mut self, ui: &egui::Ui, help: &egui::Response) {
        if self.shots_help {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(help));
        }
        let name = name_of(self.tab);
        let tab = self.tab;
        let picked = egui::Popup::menu(help)
            .align(egui::RectAlign::RIGHT_END)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| crate::help::menu(ui, tab, name))
            .and_then(|r| r.inner);
        if let Some(i) = picked {
            self.manual.show(i);
        }
    }

    /// Settings, opening to the right of its nav row.
    fn settings_menu(&mut self, ui: &egui::Ui, settings: &egui::Response) {
        if self.shots_settings {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(settings));
        }
        egui::Popup::menu(settings)
            .align(egui::RectAlign::RIGHT_END)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                widgets::popover_header(ui, "Settings", |_| {});
                ui.separator();
                // A menu stops at the window's edge: scroll rather than cut
                // off the end at a small window. The popup starts at egui's
                // default area size (400 high), so the height is asked for.
                let room = (ui.ctx().content_rect().height() - 120.0).max(160.0);
                // Room for the scroll bar beside the settings, not over
                // the ends of their rows.
                let scroll = &mut ui.spacing_mut().scroll;
                scroll.floating_allocated_width = scroll.bar_width + 4.0;
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| self.settings_ui(ui));
            });
    }
}

/// The strip under the nav's rows on a window too short for them all.
const MORE_H: f32 = 14.0;

/// With no scroll bar, a short window would hide the last rows without a
/// sign: a chevron in a strip of its own under them says there's more
/// (scroll the rows for it). Nothing in the strip once the end is in view.
fn more_below<R>(ui: &mut egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), MORE_H), Sense::hover());
    // Scrolled down: the rows above fade in under the top edge, so the
    // first one showing doesn't read as the first there is.
    if out.state.offset.y > 1.0 {
        let view = out.inner_rect;
        let bg = ui.visuals().panel_fill;
        let h = 10.0;
        for k in 0..5 {
            let t = k as f32 / 5.0;
            let band = Rect::from_min_size(
                egui::pos2(view.left(), view.top() + h * t),
                vec2(view.width(), h / 5.0 + 0.5),
            );
            ui.painter()
                .rect_filled(band, 0.0, bg.gamma_multiply(0.9 * (1.0 - t)));
        }
    }
    let hidden = out.content_size.y - out.inner_rect.height() - out.state.offset.y;
    if hidden <= 1.0 {
        return;
    }
    let p = ui.painter();
    p.hline(
        strip.x_range().shrink(6.0),
        strip.top() + 0.5,
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    p.text(
        strip.center(),
        Align2::CENTER_CENTER,
        "▾",
        FontId::proportional(theme::BODY),
        ui.visuals().weak_text_color(),
    );
}

/// A tool's name, as the nav, the title bar, the manual and Results give it.
pub(crate) fn name_of(tab: Tab) -> &'static str {
    TABS.iter().find(|t| t.0 == tab).map_or("", |t| t.1)
}

/// A tool's Ctrl shortcut ("Ctrl+1"), if it has one.
pub(crate) fn key_of(tab: Tab) -> Option<String> {
    let n = TABS.iter().position(|t| t.0 == tab)?;
    tab_key(n).map(|d| format!("Ctrl+{d}"))
}

/// One row: the icon, and its name when the nav is open.
fn nav_row(ui: &mut egui::Ui, row: &Row, labels: bool) -> egui::Response {
    let size = vec2(ui.available_width(), row_height(labels));
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    // A tool is picked like a tab; Full scan, Help, Settings and Fold do
    // something: a button. Either is unavailable while it's drawn faint.
    let kind = if row.tool {
        egui::WidgetType::SelectableLabel
    } else {
        egui::WidgetType::Button
    };
    r.widget_info(|| egui::WidgetInfo::selected(kind, !row.dim, row.on, row.label));
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let v = ui.visuals();
    let accent = theme::accent();
    let fill = if row.on {
        accent.gamma_multiply(0.16)
    } else if r.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    let p = ui.painter();
    p.rect_filled(rect, crate::theme::R_CONTROL, fill);
    // Reached with Tab: ringed, as egui rings its own widgets.
    if r.has_focus() {
        p.rect_stroke(
            rect,
            crate::theme::R_CONTROL,
            v.selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    if row.glow > 0.0 {
        map_glow(p, rect, row.glow);
    }
    let colour = if row.on {
        accent
    } else if r.hovered() {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    let colour = colour.lerp_to_gamma(accent, row.glow);
    let colour = if row.dim {
        colour.gamma_multiply(0.45)
    } else {
        colour
    };
    // A tool's icon keeps its colour whether picked, hovered or not; the
    // name and the row's fill say which is picked.
    let ink = row
        .tint
        .map_or(colour, |t| t.lerp_to_gamma(accent, row.glow));
    let ink = if row.dim {
        ink.gamma_multiply(0.45)
    } else {
        ink
    };
    let side = ICON;
    let icon_at = if labels {
        Rect::from_center_size(
            egui::pos2(rect.left() + 10.0 + side / 2.0, rect.center().y),
            Vec2::splat(side),
        )
    } else {
        Rect::from_center_size(rect.center(), Vec2::splat(side))
    };
    icons::paint(p, icon_at, row.icon, ink);
    if labels {
        p.text(
            egui::pos2(icon_at.right() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            row.label,
            FontId::proportional(theme::BODY),
            colour,
        );
    }
    if row.ring {
        map_ring(p, icon_at.expand(3.0));
    }
    r
}

/// A part's name over its rows, as the site menu names its parts.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(text)
                .small()
                .color(ui.visuals().weak_text_color()),
        );
    });
    ui.add_space(2.0);
}

/// A hairline between groups.
fn separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    let colour = ui.visuals().widgets.noninteractive.bg_stroke.color;
    ui.painter().hline(
        rect.x_range().shrink(6.0),
        rect.center().y,
        egui::Stroke::new(1.0, colour),
    );
}

/// A pulsing dot on each row whose job is running: at the row's right end
/// when the nav is open, in the icon's corner as a rail.
fn running_dots(ui: &egui::Ui, rows: &[(Rect, bool)]) {
    if rows.is_empty() {
        return;
    }
    // Slow pulse on the spinner's clock (backdrop::busy_time), held still while the window
    // isn't focused: a continuous ping can run for hours, and each frame
    // redraws the window.
    let focused = ui.input(|i| i.viewport().focused != Some(false));
    let t = crate::backdrop::busy_time(ui.ctx());
    let a = if focused {
        0.35 + 0.65 * (0.5 + 0.5 * (t * 3.0).sin())
    } else {
        1.0
    };
    for (r, open) in rows {
        let at = if *open {
            egui::pos2(r.right() - 12.0, r.center().y)
        } else {
            egui::pos2(r.center().x + 11.0, r.center().y - 10.0)
        };
        ui.painter()
            .circle_filled(at, 3.0, widgets::ok().gamma_multiply(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_is_open_by_default_unless_pinned() {
        // Open on a field laptop (1280), the window the app opens at
        // (1120) and anything bigger; the rail only on a narrow window.
        assert!(open(1280.0, None));
        assert!(open(1120.0, None));
        assert!(open(1920.0, None));
        assert!(!open(1000.0, None));
        assert!(!open(620.0, None));
        // Pinned, it stays as the user left it.
        assert!(open(620.0, Some(true)));
        assert!(!open(1920.0, Some(false)));
    }

    #[test]
    fn fold_button_pins_only_what_differs_from_the_window() {
        // Folding on a laptop pins it folded.
        assert_eq!(toggled(1280.0, None), Some(false));
        // Opening it again there is what the window would pick: unpinned.
        assert_eq!(toggled(1280.0, Some(false)), None);
        // Opening on a narrow window pins it open.
        assert_eq!(toggled(1000.0, None), Some(true));
        assert_eq!(toggled(1000.0, Some(true)), None);
    }

    #[test]
    fn every_tool_has_a_colour_of_its_own_in_every_theme() {
        use crate::map::colours::oklab;
        for t in theme::Theme::ALL {
            let panel = oklab(theme::panel_of(t));
            for (i, a) in TABS.iter().enumerate() {
                let ca = oklab(tint(a.0, t));
                // Clear of the panel it's drawn on.
                assert!((ca[0] - panel[0]).abs() >= 0.249, "{t:?}: {}", a.1);
                // And of every other tool: far enough apart to tell at a
                // glance (OKLab; 0.02 is a just-noticeable difference).
                for b in &TABS[i + 1..] {
                    let cb = oklab(tint(b.0, t));
                    let d = (0..3).map(|k| (ca[k] - cb[k]).powi(2)).sum::<f32>().sqrt();
                    assert!(d >= 0.05, "{t:?}: {} and {} ({d})", a.1, b.1);
                }
            }
        }
    }

    #[test]
    fn the_wheel_holds_every_tool_once() {
        for (tab, name, _) in TABS {
            assert_eq!(WHEEL.iter().filter(|t| *t == tab).count(), 1, "{name}");
        }
        assert_eq!(WHEEL.len(), TABS.len());
    }

    #[test]
    fn every_tool_is_in_one_nav_row() {
        for (tab, name, _) in TABS {
            let n = GROUPS.iter().filter(|g| g.tabs.contains(tab)).count();
            assert_eq!(n, 1, "{name}");
        }
        assert_eq!(first_tools().len(), GROUPS.len());
    }

    #[test]
    fn every_tab_has_its_own_icon() {
        let mut seen = std::collections::HashSet::new();
        for (tab, name, _) in TABS {
            assert!(seen.insert(format!("{:?}", icon(*tab))), "{name}");
        }
    }

    #[test]
    fn a_row_is_a_comfortable_click_target() {
        // CLAUDE.md: at least 28 points tall, for a trackpad.
        assert!(row_height(true) >= 28.0);
        assert!(row_height(false) >= 28.0);
        const { assert!(RAIL >= 44.0) };
    }
}
