//! Ping's MTU mode: the path MTU to any IPv4 host, the largest packet that
//! reaches it unfragmented. Full scan measures it to the internet only;
//! this is for a host across a VPN or a site-to-site tunnel, where the
//! classic fault lives: ping works, but RDP, SMB and Outlook hang, because
//! the tunnel's headers push full-size packets past what the path carries
//! and they vanish instead of coming back as "fragmentation needed".
//!
//! Don't Fragment pings from 1500 bytes down to 1280 (`pmtu`), each size up
//! to three tries, every echo listed as it comes back, then the verdict.
//! Logged to Results as a run of its own ("Path MTU"), not as a ping: its
//! lost replies are the measurement, not packet loss.

use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net::checks::{Item, Status};
use crate::net::icmp::{EchoResult, EchoStatus};
use crate::net::{self, netconf, pmtu};
use crate::widgets;
use eframe::egui::{self, RichText, Ui};
use std::net::{IpAddr, Ipv4Addr};

/// What Results logs it under.
pub const TOOL: &str = "Path MTU";
/// Its table: one row, the verdict. `largest` is the largest packet that
/// passed, in bytes ("" when none did).
pub const COLUMNS: &[&str] = &["target", "status", "largest", "detail"];

enum Ev {
    Resolved(Ipv4Addr),
    /// A line of the run: an echo and what came back, or what it's about
    /// to do. False for silence and errors.
    Line(bool, String),
    Verdict(Item, Option<u16>),
    Error(String),
}

#[derive(Default)]
pub struct Mtu {
    job: Option<Job<Ev>>,
    started: Option<String>,
    target: Option<Ipv4Addr>,
    lines: Vec<(bool, String)>,
    verdict: Option<(Item, Option<u16>)>,
    err: Option<String>,
}

impl Mtu {
    /// Measure the path MTU to `host`; a run already going is replaced.
    pub fn run(&mut self, ctx: &egui::Context, host: &str) {
        // A host that won't read leaves the last run as it was.
        let host = match crate::input::host(host) {
            Ok(t) => t.host,
            Err(e) => return self.err = Some(e),
        };
        self.err = None;
        self.target = None;
        self.lines.clear();
        self.verdict = None;
        self.started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            let ip = match net::resolve(&host, false) {
                Ok(IpAddr::V4(ip)) => ip,
                Ok(IpAddr::V6(ip)) => {
                    return tx.send(Ev::Error(format!(
                        "{host} has only an IPv6 address ({ip}): MTU measures IPv4 paths"
                    )));
                }
                Err(e) => return tx.send(Ev::Error(format!("could not resolve {host}: {e}"))),
            };
            tx.send(Ev::Resolved(ip));
            let route = netconf::adapter_to(ip);
            tx.send(Ev::Line(true, route_line(ip, route.as_ref())));
            let path = pmtu::Path::to(ip);
            let stop = || tx.cancelled();
            let (base, sizes) = pmtu::measure(path, &stop, &mut |size, r| {
                let (ok, text) = echo_line(size, r);
                tx.send(Ev::Line(ok, text));
            });
            if tx.cancelled() {
                return;
            }
            let vpn = route
                .as_ref()
                .filter(|a| a.vpn)
                .map(|a| netconf::label(&a.name, &a.desc));
            let verdict = pmtu::judge(path, &base, &sizes, vpn.as_deref());
            tx.send(Ev::Verdict(verdict, pmtu::largest(&sizes)));
        }));
    }

    /// Drain the worker's lines; true while it runs.
    pub fn poll(&mut self) -> bool {
        pump(&mut self.job, |ev| match ev {
            Ev::Resolved(ip) => self.target = Some(ip),
            Ev::Line(ok, text) => self.lines.push((ok, text)),
            Ev::Verdict(item, largest) => self.verdict = Some((item, largest)),
            Ev::Error(e) => self.err = Some(e),
        })
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    pub fn stop(&self) {
        if let Some(j) = &self.job {
            j.stop();
        }
    }

    pub fn error(&self) -> &Option<String> {
        &self.err
    }

    /// Start time of the run in progress.
    pub fn running_since(&self) -> Option<&str> {
        self.job.as_ref().and(self.started.as_deref())
    }

    /// The lines so far and the verdict; None until something has run.
    pub fn output(&self) -> Option<String> {
        (!self.lines.is_empty() || self.verdict.is_some()).then(|| self.report())
    }

    fn report(&self) -> String {
        let mut s: String = self.lines.iter().map(|(_, l)| format!("{l}\n")).collect();
        if let Some((v, _)) = &self.verdict {
            s += &format!("\n[{:>4}] {}: {}\n", tag(v.status), v.check, v.detail);
        }
        s
    }

    /// Start time, logged text and table of a run that has just ended, once.
    pub fn take_finished(&mut self) -> Option<(String, String, Option<Table>)> {
        if self.job.is_some() {
            return None;
        }
        let started = self.started.take()?;
        let table = self.verdict.as_ref().map(|(v, largest)| Table {
            columns: COLUMNS,
            rows: vec![vec![
                self.target.map(|t| t.to_string()).unwrap_or_default(),
                v.status.tag().to_string(),
                largest.map(|n| n.to_string()).unwrap_or_default(),
                v.detail.clone(),
            ]],
        });
        Some((started, log::body(self.output(), &self.err), table))
    }

    /// The tab's body in MTU mode, under the run bar.
    pub fn ui(&self, ui: &mut Ui) {
        let running = self.job.is_some();
        let fresh = self.lines.is_empty() && self.verdict.is_none() && !running;
        // Drawn before the first run too, empty, as on every tab: the
        // content starts at the same height.
        widgets::status_row(
            ui,
            |ui| {
                if fresh {
                    return;
                }
                if let Some(ip) = self.target {
                    ui.label(RichText::new(ip.to_string()).strong());
                    ui.separator();
                }
                match &self.verdict {
                    Some((v, largest)) => {
                        let c = colour(ui, v.status);
                        let said = match largest {
                            Some(n) => format!("Largest packet through: {n} B"),
                            None => "No size from 1280 B up got through".into(),
                        };
                        ui.label(RichText::new(said).color(c));
                    }
                    None if running => {
                        ui.weak("Measuring…");
                    }
                    None => {
                        ui.weak("Stopped");
                    }
                }
            },
            |ui| {
                ui.add_enabled_ui(self.output().is_some(), |ui| {
                    widgets::save_button(ui, "path-mtu", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );
        if fresh {
            widgets::empty_state(
                ui,
                "Find a path's MTU",
                "Enter a host and press Enter: Don't Fragment pings find the largest packet \
                 that reaches it whole, from 1500 bytes down to 1280. Use a host across a VPN \
                 or a site-to-site tunnel when ping works but RDP, file shares or Outlook \
                 hang.",
                &[],
            );
            return;
        }
        if let Some((v, _)) = &self.verdict {
            let c = colour(ui, v.status);
            ui.label(RichText::new(&v.detail).color(c));
            ui.add_space(4.0);
        }
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show_rows(ui, row_h, self.lines.len(), |ui, range| {
                for (ok, line) in &self.lines[range] {
                    let c = if *ok {
                        ui.visuals().text_color()
                    } else {
                        widgets::bad()
                    };
                    // No wrapping: show_rows needs a fixed row height.
                    ui.add(egui::Label::new(RichText::new(line).monospace().color(c)).extend());
                }
            });
    }

    /// For the scene tour: a finished run through a VPN with a black hole
    /// inside the tunnel, through the real search and verdict. Nothing sent.
    pub fn sample_for_shots(&mut self) {
        let ip = Ipv4Addr::new(10, 20, 0, 5);
        let path = pmtu::Path::to(ip);
        let mut lines = vec![(
            true,
            route_line(
                ip,
                Some(&netconf::Adapter {
                    name: "wg0".into(),
                    vpn: true,
                    mtu: Some(1420),
                    ..Default::default()
                }),
            ),
        )];
        let answer = |size: u16| {
            let mut r = EchoResult {
                from: Some(IpAddr::V4(ip)),
                rtt_ms: 31.4,
                ttl: Some(63),
                status: EchoStatus::Reply,
                mtu: None,
            };
            if size > 1420 {
                r.from = None;
                r.mtu = Some(1420);
                r.status = EchoStatus::Error("packet too big".into());
            } else if size > 1380 {
                r.from = None;
                r.status = EchoStatus::Timeout;
            }
            r
        };
        let base = answer(pmtu::BASELINE);
        lines.push(echo_line(pmtu::BASELINE, &base));
        let sizes = pmtu::search(
            path.low,
            |size| {
                pmtu::try_size(
                    || {
                        let r = answer(size);
                        lines.push(echo_line(size, &r));
                        r
                    },
                    3,
                    &|| false,
                )
            },
            &|| false,
        );
        let verdict = pmtu::judge(path, &pmtu::Probe::Through, &sizes, Some("wg0"));
        self.target = Some(ip);
        self.started = Some(log::now());
        self.lines = lines;
        self.verdict = Some((verdict, pmtu::largest(&sizes)));
    }
}

/// "Route to 10.20.0.5: wg0 (a VPN), link MTU 1420", then what's tried.
fn route_line(ip: Ipv4Addr, a: Option<&netconf::Adapter>) -> String {
    let via = match a {
        Some(a) => {
            let what = if a.vpn { " (a VPN)" } else { "" };
            let mtu = a.mtu.map(|m| format!(", link MTU {m}")).unwrap_or_default();
            format!("{}{what}{mtu}", netconf::label(&a.name, &a.desc))
        }
        None => "adapter unknown".into(),
    };
    format!(
        "Route to {ip}: {via}. Don't Fragment pings from {} bytes down to {}, up to 3 tries a \
         size.",
        pmtu::HIGH,
        pmtu::TUNNEL_LOW
    )
}

/// One echo as a line: its whole packet size and what came back. False
/// for silence and errors (a "too big" is an answer: discovery working).
fn echo_line(size: u16, r: &EchoResult) -> (bool, String) {
    let from = r.from.map(|a| a.to_string());
    let text = match &r.status {
        EchoStatus::Reply => format!(
            "reply from {}: time={}",
            from.unwrap_or_default(),
            widgets::fmt_ms(r.rtt_ms)
        ),
        _ if r.too_big() => {
            let mtu = r.mtu.map(|m| format!(" (MTU {m})")).unwrap_or_default();
            match from {
                Some(f) => format!("fragmentation needed, from {f}{mtu}"),
                None => format!("too big for this computer to send{mtu}"),
            }
        }
        EchoStatus::Timeout => "no answer".into(),
        EchoStatus::TtlExpired => format!("{}: TTL expired in transit", from.unwrap_or_default()),
        EchoStatus::Unreachable(m) => format!("{}: {m}", from.unwrap_or_default()),
        EchoStatus::Error(m) => format!("error: {m}"),
    };
    let ok = r.is_reply() || r.too_big();
    (ok, format!("{size:>5} B  {text}"))
}

fn tag(s: Status) -> &'static str {
    match s {
        Status::Ok => "OK",
        Status::Warn => "WARN",
        Status::Fail => "FAIL",
        Status::Unknown => "--",
    }
}

fn colour(ui: &Ui, s: Status) -> egui::Color32 {
    match s {
        Status::Ok => widgets::ok(),
        Status::Warn => widgets::warn(),
        Status::Fail => widgets::bad(),
        Status::Unknown => ui.visuals().weak_text_color(),
    }
}

/// Results' few words for a run: "1420 B · black hole" and the like.
pub fn summary(rows: &[Vec<String>]) -> String {
    let Some(r) = rows.first() else {
        return String::new();
    };
    let largest = r.get(2).filter(|l| !l.is_empty());
    let status = r.get(1).map_or("", String::as_str);
    match (largest, status) {
        (Some(n), "warn") => format!("black hole above {n} B"),
        (Some(n), _) => format!("{n} B through"),
        (None, "warn") => "black hole from 1280 B up".into(),
        (None, _) => "couldn't measure".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tunnel_run_reads_as_lines_a_verdict_and_a_few_words() {
        let mut m = Mtu::default();
        m.sample_for_shots();
        let (_, text, table) = m.take_finished().expect("a finished run");
        assert!(text.starts_with("Route to 10.20.0.5: wg0 (a VPN), link MTU 1420."));
        assert!(text.contains(" 1500 B  too big for this computer to send (MTU 1420)"));
        assert!(text.contains(" 1381 B  no answer"));
        assert!(text.contains(" 1380 B  reply from 10.20.0.5"));
        assert!(
            text.contains("[WARN] Path MTU: Silence above 1380 bytes"),
            "{text}"
        );
        let t = table.expect("a table");
        assert_eq!(t.rows[0][..3], ["10.20.0.5", "warn", "1380"]);
        assert_eq!(summary(&t.rows), "black hole above 1380 B");
        assert!(m.take_finished().is_none(), "once");
        let row = |s: &str, l: &str| vec![vec!["x".into(), s.into(), l.into(), String::new()]];
        assert_eq!(summary(&row("ok", "1420")), "1420 B through");
        assert_eq!(summary(&row("unknown", "")), "couldn't measure");
        // Every echo says its whole packet size: 84 is the baseline ping.
        assert!(text.contains("   84 B  reply"), "{text}");
    }
}
