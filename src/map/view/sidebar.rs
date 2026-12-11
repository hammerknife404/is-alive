//! The controls drawn over the map: zoom buttons, and Layers, the panel of
//! sites, roles and findings (the legend is in `legend`, the toolbar in
//! `toolbar`).

use super::*;

/// How wide Layers is, over the canvas's left edge.
pub(super) const SIDE_W: f32 = 272.0;

/// A section of Layers to bring into view as it opens: the findings pill
/// opens it at ACTION ITEMS, a comparison at SINCE.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum SideJump {
    Since,
    Actions,
}

impl MapView {
    /// Open Layers, scrolled to `to`.
    pub(super) fn open_side_at(&mut self, to: SideJump) {
        self.side = true;
        self.side_jump = Some(to);
    }

    /// Pills in the canvas's top right corner for a view that changes what
    /// the map shows, each with its ×: a Links view that leaves lines out
    /// (a click shows them all again), and a comparison with a saved map
    /// (a click stops comparing).
    pub(super) fn pills(&mut self, ui: &mut Ui, rect: Rect) {
        let mut y = rect.min.y + 52.0;
        if self.links != Links::All {
            let tip = format!(
                "{}.\nClick to show all links again (or right-click the map, Links)",
                self.links.tip()
            );
            if let Some(r) = pill(ui, rect, y, &format!("{}  ×", self.links.name()), &tip) {
                if r.clicked() {
                    self.links = Links::All;
                    self.lay.links = Links::All;
                }
                y = r.rect.max.y + 6.0;
            }
        }
        if let Some(s) = &self.since {
            let tip = format!(
                "Compared with the saved map \"{}\", saved {}: cards new or changed since                  then are marked, and Layers lists them with the devices gone.\nClick to stop                  comparing",
                s.name,
                s.day()
            );
            let text = format!("Since {}  ×", widgets::short(&s.name, 28));
            if pill(ui, rect, y, &text, &tip).is_some_and(|r| r.clicked()) {
                self.since = None;
            }
        }
    }

    /// − 100% + Fit in the bottom right of the canvas `rect` (of `place`,
    /// beside a floating inspector), for when there's no wheel.
    pub(super) fn zoom_controls(&mut self, ui: &mut Ui, rect: Rect, place: Rect) {
        let h = crate::theme::TARGET_H;
        let mut x = place.max.x - 10.0;
        let y = place.max.y - 10.0 - h;
        let mut button = |ui: &mut Ui, w: f32, text: &str, tip: &str| {
            x -= w;
            let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
            x -= 4.0;
            ui.put(r, egui::Button::new(text))
                .on_hover_text(tip)
                .clicked()
        };
        // Beside a panel on a narrow window the canvas left can be short:
        // Centre and the % go first (the keys and the wheel still do both),
        // so Save keeps its place beside the row, then − and +, so the row
        // never reaches over Layers (`tabs::zoom_row`).
        let row = tabs::zoom_row(place.width());
        let fit = button(ui, 40.0, "Fit", "Show the whole map (F)");
        let all = row.all;
        let center = all
            && button(
                ui,
                66.0,
                "Centre",
                "Move the middle of the map to the middle of the view, at this zoom",
            );
        let plus_minus = row.plus_minus;
        let zoom_in = plus_minus && button(ui, 28.0, "+", "Zoom in (+)");
        let pct = format!("{:.0}%", self.zoom * 100.0);
        let reset = all && button(ui, 54.0, &pct, "Back to 100% (0)");
        let zoom_out = plus_minus && button(ui, 28.0, "−", "Zoom out (−)");
        self.explode_controls(ui, place);
        let target = if zoom_in {
            Some(self.zoom * 1.25)
        } else if zoom_out {
            Some(self.zoom / 1.25)
        } else if reset {
            Some(1.0)
        } else {
            None
        };
        if fit {
            self.fit_view(rect);
        } else if center {
            self.center(rect);
        } else if let Some(z) = target {
            self.zoom_about_middle(rect, z);
        }
    }

    /// Ease to zoom `z`, about the middle of what the canvas `rect` leaves
    /// in sight beside the panels.
    pub(super) fn zoom_about_middle(&mut self, rect: Rect, z: f32) {
        let z = z.clamp(MIN_ZOOM, MAX_ZOOM);
        let at = self.beside_panel(rect).center();
        let mid = self.to_world(rect, at);
        self.aim = Some((at - rect.min - mid.to_vec2() * z, z));
        self.follow = false;
    }

    /// Select every card at `site` (its card, when collapsed), lighting
    /// the whole group's connections, and bring its box into view.
    pub(super) fn show_site(&mut self, view: Rect, site: &str) {
        let cards: Vec<usize> = (0..self.map.nodes.len())
            .filter(|&i| {
                let n = &self.map.nodes[i];
                n.site.as_deref() == Some(site) && n.zone != Zone::Internet
            })
            .collect();
        let Some(&first) = cards.first() else {
            return;
        };
        self.select_group(first, &cards);
        let boxed = self
            .lay
            .boxes
            .iter()
            .find(|b| b.tree && b.title == site && !self.exploded());
        let area = match boxed {
            Some(b) => b.rect,
            None => cards
                .iter()
                .filter_map(|&i| Some(layout::card_rect(&self.map.nodes[i], self.target(i)?)))
                .fold(Rect::NOTHING, |r, c| r.union(c)),
        };
        let seen = self.settled(view);
        self.fit_to(view, seen, area);
        self.follow = false;
    }

    /// Layers: sites, roles to fade in and out, and the action items, worst
    /// first, as /mapnetwork's maps have them. Shut until asked for.
    ///
    /// It lies over the canvas's left edge rather than taking room from it,
    /// so opening it never changes the map's zoom: flush with the edges
    /// from 1440 points wide, floating with a shadow below that.
    pub(super) fn sidebar(
        &mut self,
        ui: &mut Ui,
        focus: &mut Option<Vec<usize>>,
        focus_site: &mut Option<String>,
    ) {
        self.side_cover = 0.0;
        // In from its edge as it opens (theme::appear), like the inspector.
        let shown = crate::theme::appear(ui.ctx(), egui::Id::new("map_side_appear"), self.side);
        if !self.side {
            return;
        }
        let canvas = ui.available_rect_before_wrap();
        let w = SIDE_W.min(canvas.width() - 100.0).max(160.0);
        let flush = ui.ctx().content_rect().width() >= crate::nav::WIDE_FROM;
        let v = ui.visuals().clone();
        let sites = self.site_counts();
        let mut flip_all: Option<bool> = None;
        let counts: Vec<(Zone, usize)> = Zone::ALL
            .iter()
            .map(|&z| (z, self.map.nodes.iter().filter(|n| n.zone == z).count()))
            .filter(|c| c.1 > 0 && c.0 != Zone::Internet)
            .collect();
        let mut findings: Vec<(Sev, String, Vec<usize>)> = self
            .map
            .findings
            .iter()
            .map(|f| (f.sev, f.text.clone(), f.nodes.clone()))
            .collect();
        findings.sort_by_key(|f| f.0);
        let (mut hide, mut flip) = (false, None);
        let mut since_ev = None;
        let jump = self.side_jump;
        let mut jumped = false;
        egui::Area::new(egui::Id::new("map_side"))
            .order(egui::Order::Middle)
            .fixed_pos(canvas.min - vec2((1.0 - shown) * crate::inspector::SLIDE, 0.0))
            .show(ui.ctx(), |ui| {
                // Never from nothing: readable from its first frame.
                ui.multiply_opacity(
                    crate::inspector::FAINT + (1.0 - crate::inspector::FAINT) * shown,
                );
                egui::Frame::new()
                    .fill(crate::theme::solid(v.panel_fill))
                    .stroke(v.widgets.noninteractive.bg_stroke)
                    .inner_margin(egui::Margin::same(10))
                    .shadow(if flush {
                        egui::Shadow::NONE
                    } else {
                        egui::Shadow {
                            offset: [8, 0],
                            blur: 24,
                            spread: 0,
                            color: Color32::from_black_alpha(90),
                        }
                    })
                    .show(ui, |ui| {
                        ui.set_width(w - 20.0);
                        ui.set_height(canvas.height() - 20.0);
                        ui.horizontal(|ui| {
                            ui.strong("Layers");
                            ui.weak(widgets::plural(self.map.nodes.len(), "card", "cards"));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    hide = crate::inspector::icon_button(
                            ui,
                            "×",
                            "Close Layers (the Layers button opens it again; Esc on a small \
                             window)",
                        )
                        .clicked();
                                },
                            );
                        });
                        // What the map is, in one line: /mapnetwork's title and counts.
                        if !self.map.summary.is_empty() {
                            ui.add(
                                egui::Label::new(RichText::new(&self.map.summary).small().weak())
                                    .wrap(),
                            );
                        }
                        ui.separator();
                        // A bar of its own, not one floating over the counts.
                        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                        // Opened at SINCE: it's at the top.
                        let mut scroll = egui::ScrollArea::vertical()
                            .id_salt("map_side_scroll")
                            .auto_shrink(false);
                        if jump == Some(SideJump::Since) {
                            scroll = scroll.vertical_scroll_offset(0.0);
                        }
                        jumped = !ui.is_sizing_pass();
                        scroll.show(ui, |ui| {
                            if let Some(s) = &self.since {
                                since_ev = super::since::since_side(ui, s, &self.map);
                            }
                            if !sites.is_empty() {
                                egui::CollapsingHeader::new(
                                    RichText::new(format!("SITES ({})", sites.len()))
                                        .small()
                                        .strong(),
                                )
                                .id_salt("map_side_sites")
                                .default_open(true)
                                .show(ui, |ui| {
                                    // One site: nothing to fold all of.
                                    if sites.len() > 1 {
                                        ui.horizontal(|ui| {
                                            let any_open = sites.iter().any(|s| !s.2);
                                            let any_closed = sites.iter().any(|s| s.2);
                                            if ui
                                                .add_enabled(
                                                    any_open,
                                                    egui::Button::new("Collapse all"),
                                                )
                                                .on_hover_text("Fold every site to one card")
                                                .clicked()
                                            {
                                                flip_all = Some(true);
                                            }
                                            if ui
                                                .add_enabled(
                                                    any_closed,
                                                    egui::Button::new("Expand all"),
                                                )
                                                .on_hover_text("Open every site again")
                                                .clicked()
                                            {
                                                flip_all = Some(false);
                                            }
                                        });
                                    }
                                    for (site, n, closed) in &sites {
                                        let row = ui.horizontal(|ui| {
                                            // 28 high: the whole row is the target.
                                            ui.set_min_height(crate::theme::TARGET_H);
                                            let (d, _) = ui.allocate_exact_size(
                                                vec2(14.0, 14.0),
                                                Sense::hover(),
                                            );
                                            let toggle = ui.interact(
                                                egui::Rect::from_center_size(
                                                    d.center(),
                                                    vec2(22.0, crate::theme::TARGET_H),
                                                ),
                                                ui.id().with(("site_flip", site)),
                                                Sense::click(),
                                            );
                                            let c = if toggle.hovered() {
                                                ui.visuals().strong_text_color()
                                            } else {
                                                ui.visuals().text_color()
                                            };
                                            chevron(ui.painter(), d.center(), 4.5, !closed, c);
                                            let toggle = toggle.on_hover_text(if *closed {
                                                "Expand this site"
                                            } else {
                                                "Collapse this site to one card"
                                            });
                                            if toggle.clicked() {
                                                self.flip_sites.push(site.clone());
                                            }
                                            if toggle.hovered() {
                                                ui.ctx().set_cursor_icon(
                                                    egui::CursorIcon::PointingHand,
                                                );
                                            }
                                            let text = RichText::new(site);
                                            let text = if *closed { text.italics() } else { text };
                                            // Long names cut short, the count kept.
                                            let room = (ui.available_width() - 34.0).max(40.0);
                                            ui.allocate_ui(
                                                vec2(room, ui.spacing().interact_size.y),
                                                |ui| {
                                                    // Not selectable: a click on the
                                                    // name is a click on the row.
                                                    ui.add(
                                                        egui::Label::new(text)
                                                            .truncate()
                                                            .selectable(false),
                                                    )
                                                    .on_hover_text(site);
                                                },
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| count(ui, *n),
                                            );
                                        });
                                        let r = ui
                                            .interact(
                                                row.response
                                                    .rect
                                                    .with_min_x(row.response.rect.min.x + 18.0),
                                                ui.id().with(("site_row", site)),
                                                Sense::click(),
                                            )
                                            .on_hover_text(
                                                "Show this site's cards and their connections",
                                            );
                                        if r.clicked() {
                                            *focus_site = Some(site.clone());
                                        }
                                        if r.hovered() {
                                            ui.ctx()
                                                .set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                    }
                                });
                            }
                            egui::CollapsingHeader::new(RichText::new("ROLES").small().strong())
                                .id_salt("map_side_roles")
                                .default_open(true)
                                .show(ui, |ui| {
                                    for (zone, n) in &counts {
                                        let off = self.hidden.contains(zone);
                                        let c = zone_colour(*zone);
                                        let r = ui
                                            .horizontal(|ui| {
                                                // 28 high: the whole row is the target.
                                                ui.set_min_height(crate::theme::TARGET_H);
                                                let (d, _) = ui.allocate_exact_size(
                                                    vec2(12.0, 12.0),
                                                    Sense::hover(),
                                                );
                                                if off {
                                                    ui.painter().circle_stroke(
                                                        d.center(),
                                                        4.5,
                                                        Stroke::new(1.5, c),
                                                    );
                                                } else {
                                                    ui.painter().circle_filled(d.center(), 5.0, c);
                                                }
                                                let text = RichText::new(zone.name());
                                                ui.add(
                                                    egui::Label::new(if off {
                                                        text.weak()
                                                    } else {
                                                        text
                                                    })
                                                    .selectable(false),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| count(ui, *n),
                                                );
                                            })
                                            .response
                                            .interact(Sense::click())
                                            .on_hover_text(
                                                "Click to fade this role out or back in",
                                            );
                                        if r.clicked() {
                                            flip = Some(*zone);
                                        }
                                        if r.hovered() {
                                            ui.ctx()
                                                .set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                    }
                                });
                            if !findings.is_empty() {
                                let at_actions = jump == Some(SideJump::Actions);
                                let section = egui::CollapsingHeader::new(
                                    RichText::new(format!("ACTION ITEMS ({})", findings.len()))
                                        .small()
                                        .strong(),
                                )
                                .id_salt("map_side_actions")
                                .default_open(true)
                                .open(at_actions.then_some(true))
                                .show(ui, |ui| {
                                    for (sev, text, nodes) in &findings {
                                        let c = match sev {
                                            Sev::High => widgets::bad(),
                                            Sev::Med => widgets::warn(),
                                            Sev::Low => ui.visuals().weak_text_color(),
                                        };
                                        let r = ui
                                            .horizontal_top(|ui| {
                                                // At least 28 high (a long
                                                // finding wraps taller).
                                                ui.set_min_height(crate::theme::TARGET_H);
                                                sev_word(ui, *sev, c);
                                                ui.add(
                                                    egui::Label::new(text).wrap().selectable(false),
                                                );
                                            })
                                            .response;
                                        if !nodes.is_empty() {
                                            let r = r
                                                .interact(Sense::click())
                                                .on_hover_text("Show on the map");
                                            if r.clicked() {
                                                *focus = Some(nodes.clone());
                                            }
                                            if r.hovered() {
                                                ui.ctx().set_cursor_icon(
                                                    egui::CursorIcon::PointingHand,
                                                );
                                            }
                                        }
                                        ui.add_space(4.0);
                                    }
                                });
                                // The findings pill: ACTION ITEMS at the top.
                                if at_actions {
                                    ui.scroll_to_rect(
                                        section.header_response.rect,
                                        Some(egui::Align::TOP),
                                    );
                                }
                            }
                        });
                    });
            });
        self.side_cover = w;
        // Brought into view once, not held there.
        if jumped {
            self.side_jump = None;
        }
        if hide {
            self.side = false;
        }
        match since_ev {
            Some(super::since::SinceEv::Focus(v)) => *focus = Some(v),
            Some(super::since::SinceEv::Stop) => self.since = None,
            None => {}
        }
        match flip_all {
            Some(true) => {
                self.closed = sites.into_iter().map(|s| s.0).collect();
                self.stale = true;
            }
            Some(false) => {
                self.closed.clear();
                self.stale = true;
            }
            None => {}
        }
        if let Some(z) = flip
            && !self.hidden.remove(&z)
        {
            self.hidden.insert(z);
        }
    }
}

/// One of `pills`: right-aligned in `rect` at `y`; None (not drawn) when
/// the canvas is too narrow for it.
fn pill(ui: &mut Ui, rect: Rect, y: f32, text: &str, tip: &str) -> Option<egui::Response> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let w = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
        + 18.0;
    let r = Rect::from_min_size(
        pos2(rect.max.x - 10.0 - w, y),
        vec2(w, crate::theme::TARGET_H),
    );
    if r.min.x < rect.min.x + 40.0 {
        return None;
    }
    Some(
        ui.put(
            r,
            egui::Button::new(text).corner_radius(crate::theme::R_PILL),
        )
        .on_hover_text(tip),
    )
}

/// How bad a finding is, in words as well as colour ("high", "med",
/// "low"), in a column of its own as the inspector has it.
fn sev_word(ui: &mut Ui, sev: Sev, c: Color32) {
    ui.allocate_ui_with_layout(
        vec2(34.0, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Min),
        |ui| {
            ui.set_min_width(34.0 - ui.spacing().item_spacing.x);
            ui.add(
                egui::Label::new(RichText::new(sev.label()).monospace().color(c)).selectable(false),
            );
        },
    );
}

/// A row's count, right-aligned: part of the row, so not selectable.
fn count(ui: &mut Ui, n: usize) {
    ui.add(egui::Label::new(RichText::new(n.to_string()).weak()).selectable(false));
}
