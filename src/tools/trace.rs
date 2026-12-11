use crate::input::Field;
use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net;
use crate::net::icmp::{self, EchoStatus};
use crate::widgets::{self, Action};
use eframe::egui::{self, RichText, Ui};
use std::net::IpAddr;

/// Results (CSV export, the saved log): one row per result, these columns.
pub const COLUMNS: &[&str] = &[
    "host", "ip", "hop", "address", "name", "rtt1_ms", "rtt2_ms", "rtt3_ms", "note",
];

const PROBES: usize = 3;

struct Hop {
    ttl: u8,
    rtts: [Option<f64>; PROBES],
    addr: Option<IpAddr>,
    name: Option<String>,
    note: String,
}

impl Hop {
    /// What a hop says beside its address: its name, and why it ended
    /// (unreachable, filtered) when it did. A name alone would hide that.
    fn label(&self) -> String {
        match (self.name.as_deref(), self.note.as_str()) {
            (Some(n), "") => n.to_string(),
            (Some(n), note) => format!("{n} · {note}"),
            (None, note) => note.to_string(),
        }
    }
}

enum Ev {
    Resolved(IpAddr),
    Hop(Hop),
    Done(bool),
    Error(String),
}

pub struct TraceTool {
    host: String,
    /// The host the last run traced, as typed then: what its report and
    /// table name.
    ran_host: String,
    max_hops: u8,
    timeout_ms: u32,
    resolve_names: bool,
    prefer_v6: bool,
    job: Option<Job<Ev>>,
    run_started: Option<String>,
    target: Option<IpAddr>,
    hops: Vec<Hop>,
    reached: Option<bool>,
    err: Option<String>,
}

impl Default for TraceTool {
    fn default() -> Self {
        Self {
            host: String::new(),
            ran_host: String::new(),
            max_hops: 30,
            timeout_ms: 1000,
            resolve_names: true,
            prefer_v6: false,
            job: None,
            run_started: None,
            target: None,
            hops: Vec::new(),
            reached: None,
            err: None,
        }
    }
}

impl TraceTool {
    /// Drain worker messages. Called every frame so results stay current
    /// while another tab is shown.
    pub fn poll(&mut self) -> bool {
        pump(&mut self.job, |ev| match ev {
            Ev::Resolved(ip) => self.target = Some(ip),
            Ev::Hop(h) => self.hops.push(h),
            Ev::Done(r) => self.reached = Some(r),
            Ev::Error(e) => self.err = Some(e),
        })
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let running = self.poll();

        let mut enter = false;
        ui.horizontal(|ui| {
            enter |= widgets::field(
                ui,
                "Host",
                Field::Host,
                &mut self.host,
                widgets::MAIN_W,
                "hostname or IP",
            );
            match widgets::run_button(ui, running, enter) {
                Action::Start => self.start(ui.ctx()),
                Action::Stop => self.job.as_ref().map_or((), Job::stop),
                Action::None => {}
            }
        });
        let mut summary = vec![
            format!("{} hops at most", self.max_hops),
            format!("timeout {} ms", self.timeout_ms),
            if self.resolve_names {
                "names"
            } else {
                "no names"
            }
            .to_string(),
        ];
        if self.prefer_v6 {
            summary.push("IPv6 first".into());
        }
        widgets::options(ui, "trace", &summary, |ui| {
            ui.horizontal_wrapped(|ui| {
                widgets::num(ui, "Max hops", &mut self.max_hops, 1..=64, "");
                widgets::num(ui, "Timeout", &mut self.timeout_ms, 100..=10_000, " ms");
                crate::widgets::tick(
                    ui,
                    true,
                    egui::Checkbox::new(&mut self.resolve_names, "Resolve names"),
                );
                crate::widgets::tick(
                    ui,
                    true,
                    egui::Checkbox::new(&mut self.prefer_v6, "Prefer IPv6"),
                );
            });
        });
        widgets::error(ui, &self.err);
        ui.separator();

        widgets::status_row(
            ui,
            |ui| {
                if let Some(ip) = self.target {
                    ui.label(RichText::new(format!("Tracing {ip}")).strong());
                }
                match self.reached {
                    Some(true) => {
                        _ = ui.label(RichText::new("✔ destination reached").color(widgets::ok()))
                    }
                    Some(false) => {
                        _ = ui
                            .label(RichText::new("destination not reached").color(widgets::warn()))
                    }
                    None => {}
                }
            },
            |ui| {
                ui.add_enabled_ui(!self.hops.is_empty(), |ui| {
                    widgets::save_button(ui, "traceroute", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );
        if self.hops.is_empty() && !running {
            widgets::empty_state(
                ui,
                "Trace the route to a host",
                "Enter a host and press Enter. Each router on the way is listed with three round-trip times.",
                &[],
            );
            return;
        }

        // The header stays put above the hops: fixed columns rather than a
        // grid, so a long trace scrolls under it. Numbers right-aligned,
        // text left; the address column as wide as the widest address.
        let mono = egui::TextStyle::Monospace.resolve(ui.style());
        let ink = ui.visuals().text_color();
        let addr_w = self
            .hops
            .iter()
            .filter_map(|h| h.addr)
            .map(|a| {
                ui.painter()
                    .layout_no_wrap(a.to_string(), mono.clone(), ink)
                    .size()
                    .x
            })
            .fold(ADDR_MIN_W, f32::max);
        let cols = [
            (HOP_W, true),
            (RTT_W, true),
            (RTT_W, true),
            (RTT_W, true),
            (addr_w + COL_GAP, false),
        ];
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + 8.0;
        ui.horizontal(|ui| {
            for (h, (w, right)) in ["Hop", "RTT 1", "RTT 2", "RTT 3", "Address"]
                .into_iter()
                .zip(cols)
            {
                cell(ui, w, 18.0, right, RichText::new(h).strong());
                if right {
                    ui.add_space(COL_GAP);
                }
            }
            ui.strong("Name");
        });
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (i, h) in self.hops.iter().enumerate() {
                    if i % 2 == 1 {
                        // Behind the row, as the striped tables elsewhere.
                        let top = ui.cursor().top();
                        let rect =
                            egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=top + row_h);
                        ui.painter()
                            .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
                    }
                    ui.horizontal(|ui| {
                        let mut texts = vec![RichText::new(h.ttl.to_string()).monospace()];
                        for r in h.rtts {
                            texts.push(
                                RichText::new(r.map_or("*".into(), widgets::fmt_ms)).monospace(),
                            );
                        }
                        texts.push(match h.addr {
                            Some(a) => RichText::new(a.to_string()).monospace(),
                            None => RichText::new("request timed out").weak(),
                        });
                        for (t, (w, right)) in texts.into_iter().zip(cols) {
                            cell(ui, w, row_h, right, t);
                            if right {
                                ui.add_space(COL_GAP);
                            }
                        }
                        ui.label(h.label());
                    });
                }
            });
    }

    /// Start time and logged text of a run that has just ended, once.
    pub fn take_finished(&mut self) -> Option<(String, String, Option<Table>)> {
        if self.job.is_some() {
            return None;
        }
        let started = self.run_started.take()?;
        let out = self.output();
        let table = out.as_ref().and_then(|_| self.table());
        Some((started, log::body(out, &self.err), table))
    }

    /// Start time of the run in progress.
    pub fn running_since(&self) -> Option<&str> {
        self.job.as_ref().and(self.run_started.as_deref())
    }

    /// Report text for the Results tab; None until something has run.
    pub fn output(&self) -> Option<String> {
        (!self.hops.is_empty()).then(|| self.report())
    }

    fn report(&self) -> String {
        let mut s = format!("Traceroute to {}\n", self.ran_host);
        for h in &self.hops {
            let rtts: Vec<String> = h
                .rtts
                .iter()
                .map(|r| r.map_or("*".into(), widgets::fmt_ms))
                .collect();
            let addr = h.addr.map_or("request timed out".into(), |a| a.to_string());
            let name = h.label();
            s += &format!(
                "{:>3}  {:>7} {:>7} {:>7}  {addr}  {name}\n",
                h.ttl, rtts[0], rtts[1], rtts[2]
            );
        }
        s
    }

    fn table(&self) -> Option<Table> {
        let rows = self
            .hops
            .iter()
            .map(|h| {
                let mut row = vec![
                    self.ran_host.clone(),
                    log::cell(self.target),
                    h.ttl.to_string(),
                    log::cell(h.addr),
                    h.name.clone().unwrap_or_default(),
                ];
                row.extend(h.rtts.iter().map(|r| r.map(log::ms).unwrap_or_default()));
                row.push(h.note.clone());
                row
            })
            .collect();
        Some(Table {
            columns: COLUMNS,
            rows,
        })
    }

    /// Start a run with the given target (used by the full scan).
    pub fn run(&mut self, ctx: &egui::Context, host: &str) {
        self.host = host.into();
        self.start(ctx);
    }

    /// The first hop of the last run with a public address: the ISP's
    /// side of the way out, to tell which WAN the LAN leaves by.
    pub fn first_public_hop(&self) -> Option<std::net::Ipv4Addr> {
        self.hops.iter().find_map(|h| match h.addr {
            Some(IpAddr::V4(a)) if crate::map::topology::is_public(a) => Some(a),
            _ => None,
        })
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    fn start(&mut self, ctx: &egui::Context) {
        // A host that won't read leaves the last trace as it was.
        let host = match crate::input::host(&self.host) {
            Ok(t) => t.host,
            Err(e) => return self.err = Some(e),
        };
        self.err = None;
        self.target = None;
        self.reached = None;
        self.hops.clear();
        self.ran_host = self.host.trim().to_string();
        let (max, timeout, names, v6) = (
            self.max_hops,
            self.timeout_ms,
            self.resolve_names,
            self.prefer_v6,
        );

        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            let ip = match net::resolve(&host, v6) {
                Ok(ip) => ip,
                Err(e) => return tx.send(Ev::Error(format!("could not resolve {host}: {e}"))),
            };
            tx.send(Ev::Resolved(ip));
            for ttl in 1..=max {
                let mut hop = Hop {
                    ttl,
                    rtts: [None; PROBES],
                    addr: None,
                    name: None,
                    note: String::new(),
                };
                let mut reached = false;
                // An error with no router behind it is this computer's (no
                // ping program, a send refused): every hop would just time
                // out, which reads as the network's fault.
                let mut local = None;
                for slot in hop.rtts.iter_mut() {
                    if tx.cancelled() {
                        return;
                    }
                    let r = icmp::echo(ip, ttl, timeout, 32);
                    if r.from.is_some() {
                        hop.addr = hop.addr.or(r.from);
                        *slot = Some(r.rtt_ms);
                    }
                    match r.status {
                        EchoStatus::Reply => reached = true,
                        EchoStatus::Unreachable(m) => hop.note = m,
                        EchoStatus::Error(m) if r.from.is_none() => local = Some(m),
                        _ => {}
                    }
                }
                if let Some(m) = local.filter(|_| hop.addr.is_none()) {
                    tx.send(Ev::Hop(hop));
                    return tx.send(Ev::Error(format!(
                        "stopped at hop {ttl}: {m}. That's this computer, not the network"
                    )));
                }
                if names {
                    hop.name = hop.addr.and_then(net::reverse);
                }
                let stop = reached || !hop.note.is_empty();
                tx.send(Ev::Hop(hop));
                if stop {
                    return tx.send(Ev::Done(reached));
                }
            }
            tx.send(Ev::Done(false));
        }));
    }
}

/// The hop table's fixed columns: the hop, each round trip, the least an
/// address takes, and the gap after a number.
const HOP_W: f32 = 32.0;
const RTT_W: f32 = 64.0;
const ADDR_MIN_W: f32 = 120.0;
const COL_GAP: f32 = 12.0;

/// One cell of the hop table, `w` wide: a number right-aligned, text left.
fn cell(ui: &mut Ui, w: f32, h: f32, right: bool, t: RichText) {
    let layout = if right {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.allocate_ui_with_layout(egui::vec2(w, h), layout, |ui| {
        ui.set_min_size(egui::vec2(w, h));
        ui.add(egui::Label::new(t).truncate());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that won't read leaves the last trace; the report names the
    /// host traced, not what the box says now.
    #[test]
    fn a_bad_host_keeps_the_last_trace() {
        let mut t = TraceTool {
            ran_host: "gw.example".into(),
            hops: vec![Hop {
                ttl: 1,
                rtts: [Some(1.0); PROBES],
                addr: None,
                name: None,
                note: String::new(),
            }],
            ..Default::default()
        };
        t.host = "not a host!".into();
        t.start(&egui::Context::default());
        assert!(t.err.is_some() && t.job.is_none());
        assert_eq!(t.hops.len(), 1);
        assert!(t.report().starts_with("Traceroute to gw.example"));
        assert_eq!(t.table().unwrap().rows[0][0], "gw.example");
    }
}
