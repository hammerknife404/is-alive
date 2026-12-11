use crate::input::Field;
use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net::dnsq::{self, Client};
use crate::net::domain::{self, CORE, Check, NAMES, Status};
use crate::widgets::{self, Action};
use eframe::egui::{self, Color32, RichText, Ui};
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

/// Results (CSV export, the saved log): one row per result, these columns.
pub const COLUMNS: &[&str] = &[
    "domain",
    "resolver",
    "section",
    "check",
    "check_status",
    "kind",
    "status",
    "text",
];

const DEFAULT_RESOLVER: &str = "1.1.1.1";

enum Ev {
    /// The resolver asked (its IP), and why it isn't the one in the box.
    Resolver(String, Option<String>),
    Check(usize, Check),
    Done(f64),
}

pub struct AdvancedTool {
    domain: String,
    resolver: String,
    selectors: String,
    job: Option<Job<Ev>>,
    run_started: Option<String>,
    /// Domain and resolver of the last run, for the report header.
    ran: (String, String),
    /// Why the last run asked another resolver than the box's.
    note: Option<String>,
    checks: Vec<Option<Check>>,
    took: Option<f64>,
    err: Option<String>,
}

impl Default for AdvancedTool {
    fn default() -> Self {
        Self {
            domain: String::new(),
            resolver: DEFAULT_RESOLVER.into(),
            selectors: String::new(),
            job: None,
            run_started: None,
            ran: Default::default(),
            note: None,
            checks: Vec::new(),
            took: None,
            err: None,
        }
    }
}

fn color(s: Status) -> Color32 {
    match s {
        Status::Info => Color32::GRAY,
        Status::Pass => widgets::ok(),
        Status::Warn => widgets::warn(),
        Status::Fail => widgets::bad(),
    }
}

fn icon(s: Status) -> &'static str {
    match s {
        Status::Info => "ℹ",
        Status::Pass => "✔",
        Status::Warn => "⚠",
        Status::Fail => "✖",
    }
}

impl AdvancedTool {
    /// Drain worker messages. Called every frame so results stay current
    /// while another tab is shown.
    pub fn poll(&mut self) -> bool {
        pump(&mut self.job, |ev| match ev {
            Ev::Resolver(ip, note) => {
                self.ran.1 = ip;
                self.note = note;
            }
            Ev::Check(i, c) => self.checks[i] = Some(c),
            Ev::Done(ms) => self.took = Some(ms),
        })
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let running = self.poll();

        let mut enter = false;
        ui.horizontal(|ui| {
            enter |= widgets::field(
                ui,
                "Domain",
                Field::Domain,
                &mut self.domain,
                widgets::MAIN_W,
                "example.com",
            );
            match widgets::run_button(ui, running, enter) {
                Action::Start => self.start(ui.ctx()),
                Action::Stop => self.job.as_ref().map_or((), Job::stop),
                Action::None => {}
            }
        });
        let mut summary = vec![format!(
            "resolver {}",
            if self.resolver.trim().is_empty() {
                DEFAULT_RESOLVER
            } else {
                self.resolver.trim()
            }
        )];
        if !self.selectors.trim().is_empty() {
            summary.push(format!("DKIM {}", self.selectors.trim()));
        }
        let mut go = false;
        widgets::options(ui, "domains", &summary, |ui| {
            ui.horizontal(|ui| {
                // Enter here starts a run too; the Start button above has already been drawn.
                let mut enter = widgets::field(
                    ui,
                    "Resolver",
                    Field::Resolver,
                    &mut self.resolver,
                    110.0,
                    DEFAULT_RESOLVER,
                );
                ui.separator();
                enter |= widgets::field(
                    ui,
                    "DKIM",
                    Field::Selectors,
                    &mut self.selectors,
                    160.0,
                    "s1024, mykey",
                );
                ui.weak("extra selectors; common ones are always probed")
                    .on_hover_text(domain::SELECTORS.join(", "));
                go = enter && !running;
            });
            widgets::toolbar_note(
                ui,
                "Asks the resolver directly, so you see what the internet sees.",
            );
        });
        if go {
            self.start(ui.ctx());
        }
        widgets::error(ui, &self.err);
        if let Some(n) = &self.note {
            widgets::warning(ui, n);
        }
        ui.separator();

        let done: Vec<Status> = self.checks.iter().flatten().map(Check::status).collect();
        widgets::status_row(
            ui,
            |ui| {
                if !done.is_empty() {
                    // The domain checked first: what the counts are about.
                    ui.label(RichText::new(&self.ran.0).strong());
                    ui.separator();
                    for s in [Status::Fail, Status::Warn, Status::Pass] {
                        let n = done.iter().filter(|&&d| d == s).count();
                        ui.label(
                            RichText::new(format!("{n} {}", s.tag().to_lowercase()))
                                .color(color(s)),
                        );
                    }
                    if let Some(ms) = self.took {
                        ui.weak(format!("in {}", widgets::fmt_ms(ms)));
                    } else {
                        ui.weak(format!("{}/{}", done.len(), NAMES.len()));
                    }
                }
            },
            |ui| {
                ui.add_enabled_ui(!done.is_empty(), |ui| {
                    widgets::save_button(ui, "domain", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );
        if self.checks.is_empty() {
            widgets::empty_state(
                ui,
                "Check a domain's health",
                "Enter a domain and press Enter to check MX, SPF, DMARC, DKIM, nameservers and more.",
                &[],
            );
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (i, name) in NAMES.iter().enumerate() {
                    if i == 0 || i == CORE {
                        ui.add_space(4.0);
                        ui.heading(if i == 0 {
                            "Core (email)"
                        } else {
                            "Nice-to-haves"
                        });
                    }
                    check_ui(ui, name, self.checks[i].as_ref(), running);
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
        self.checks
            .iter()
            .any(Option::is_some)
            .then(|| self.report())
    }

    fn report(&self) -> String {
        let mut s = format!("Domain health of {} via {}\n", self.ran.0, self.ran.1);
        if let Some(n) = &self.note {
            s += &format!("Note: {n}\n");
        }
        for (i, name) in NAMES.iter().enumerate() {
            if i == 0 || i == CORE {
                s += if i == 0 {
                    "\n-- Core (email) --\n"
                } else {
                    "\n-- Nice-to-haves --\n"
                };
            }
            let Some(Some(c)) = self.checks.get(i) else {
                s += &format!("[ -- ] {name}: not run\n");
                continue;
            };
            s += &format!("[{}] {name}\n", c.status().tag());
            for (st, f) in &c.findings {
                s += &format!("       {} {f}\n", icon(*st));
            }
            for r in &c.records {
                s += &format!("         | {r}\n");
            }
        }
        s
    }

    /// One row per finding and per raw record, tagged with its check.
    fn table(&self) -> Option<Table> {
        let mut rows = Vec::new();
        for (i, name) in NAMES.iter().enumerate() {
            let Some(Some(c)) = self.checks.get(i) else {
                continue;
            };
            let section = if i < CORE { "core" } else { "nice-to-have" };
            let row = |kind: &str, status: &str, text: &str| {
                vec![
                    self.ran.0.clone(),
                    self.ran.1.clone(),
                    section.to_string(),
                    name.to_string(),
                    c.status().tag().to_string(),
                    kind.to_string(),
                    status.to_string(),
                    text.to_string(),
                ]
            };
            for (st, f) in &c.findings {
                rows.push(row("finding", st.tag(), f));
            }
            for r in &c.records {
                rows.push(row("record", "", r));
            }
        }
        Some(Table {
            columns: COLUMNS,
            rows,
        })
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// Why the last run stopped short, if it did.
    pub fn error(&self) -> Option<&str> {
        self.err.as_deref()
    }

    /// Check `domain` with the resolver and DKIM selectors as they are
    /// (the user manual's screenshot tour).
    pub fn run(&mut self, ctx: &egui::Context, domain: &str) {
        self.domain = domain.into();
        self.start(ctx);
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.err = None;
        self.took = None;
        self.checks.clear();
        let shown = domain::normalize(&self.domain);
        if let Some(why) = domain::invalid(&shown) {
            self.err = Some(why.into());
            return;
        }
        // The box keeps the name as typed (bücher.de); the run uses its xn-- form.
        let d = match crate::input::dns_name(&shown) {
            Ok(d) => d,
            Err(e) => return self.err = Some(e),
        };
        let selectors = match crate::input::selectors(&self.selectors) {
            Ok(s) => s,
            Err(e) => return self.err = Some(e),
        };
        let res = if self.resolver.trim().is_empty() {
            DEFAULT_RESOLVER
        } else {
            self.resolver.trim()
        };
        let Some(server) = dnsq::parse_server(res) else {
            self.err = Some(format!("resolver must be an IP address, got '{res}'"));
            return;
        };
        self.domain = shown;
        self.ran = (d.clone(), server.ip().to_string());
        self.note = None;
        // Left at 1.1.1.1: where it doesn't answer, this machine's own DNS.
        let fallback = res == DEFAULT_RESOLVER;
        self.checks = vec![None; NAMES.len()];
        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            let t0 = Instant::now();
            let (server, note) = if fallback {
                pick_resolver(server, &dnsq::system_servers(), answers)
            } else {
                (server, None)
            };
            tx.send(Ev::Resolver(server.ip().to_string(), note));
            let c = Client::new(server);
            domain::run(&c, &d, &selectors, tx.cancel_flag(), |i, check| {
                tx.send(Ev::Check(i, check))
            });
            tx.send(Ev::Done(t0.elapsed().as_secs_f64() * 1000.0));
        }));
    }
}

/// The resolver to ask: `default`, or where it doesn't answer (a network
/// that lets DNS out only through its own servers), the first of the
/// machine's own `system` servers that does, with a note saying so.
fn pick_resolver(
    default: SocketAddr,
    system: &[IpAddr],
    answers: impl Fn(SocketAddr) -> bool,
) -> (SocketAddr, Option<String>) {
    if answers(default) {
        return (default, None);
    }
    let theirs: Vec<SocketAddr> = system
        .iter()
        .map(|&ip| SocketAddr::new(ip, 53))
        .filter(|s| *s != default)
        .collect();
    let d = default.ip();
    match theirs.iter().find(|&&s| answers(s)) {
        Some(&s) => (
            s,
            Some(format!(
                "{d} didn't answer (this network may let DNS out only through its own servers), \
                 so this machine's DNS server {} was asked instead: it may filter or rewrite \
                 answers.",
                s.ip()
            )),
        ),
        None if theirs.is_empty() => (default, Some(format!("{d} didn't answer."))),
        None => (
            default,
            Some(format!(
                "{d} didn't answer, nor did this machine's DNS servers ({}): DNS may be blocked \
                 here.",
                theirs
                    .iter()
                    .map(|s| s.ip().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        ),
    }
}

/// A resolver answers a question for the root's nameservers within a
/// second (or a second try).
fn answers(server: SocketAddr) -> bool {
    let c = Client {
        timeout: std::time::Duration::from_secs(1),
        ..Client::new(server)
    };
    c.ask(".", dnsq::NS).is_ok()
}

fn check_ui(ui: &mut Ui, name: &str, check: Option<&Check>, running: bool) {
    let Some(c) = check else {
        ui.horizontal(|ui| {
            if running {
                widgets::spinner(ui);
            } else {
                ui.weak("–");
            }
            ui.weak(name);
        });
        return;
    };
    let st = c.status();
    // Headline: the worst finding, so a collapsed row still says what's wrong.
    let headline = c
        .findings
        .iter()
        .find(|f| f.0 == st)
        .map_or("", |f| f.1.as_str());
    let mut header = egui::text::LayoutJob::default();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let fmt = |c: Color32| egui::TextFormat::simple(font.clone(), c);
    header.append(&format!("{} {} ", icon(st), st.tag()), 0.0, fmt(color(st)));
    header.append(name, 6.0, fmt(ui.visuals().strong_text_color()));
    header.append(headline, 12.0, fmt(ui.visuals().weak_text_color()));
    // A lone finding is already the headline: one row, nothing to expand.
    if c.findings.len() <= 1 && c.records.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
            ui.label(header);
        });
        return;
    }
    let lone = c.findings.len() == 1;
    egui::CollapsingHeader::new(header)
        .id_salt(("adv", name))
        .default_open(st >= Status::Warn)
        .show(ui, |ui| {
            for (s, f) in c.findings.iter().filter(|_| !lone) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(icon(*s)).color(color(*s)));
                    ui.label(f);
                });
            }
            if !c.records.is_empty() {
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(RichText::new(c.records.join("\n")).monospace().weak())
                        .selectable(true),
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> SocketAddr {
        SocketAddr::new(s.parse().unwrap(), 53)
    }

    #[test]
    fn a_resolver_that_doesnt_answer_falls_back_to_the_machines_own() {
        let default = at(DEFAULT_RESOLVER);
        let system: Vec<IpAddr> = ["1.1.1.1", "192.168.1.1", "192.168.1.2"]
            .iter()
            .map(|s| s.parse().unwrap())
            .collect();
        // 1.1.1.1 answers: asked, no note.
        assert_eq!(pick_resolver(default, &system, |_| true), (default, None));
        // Blocked: the first of the machine's own that answers (1.1.1.1 in
        // its list isn't asked twice), and the note says which and why.
        let (s, note) = pick_resolver(default, &system, |s| s == at("192.168.1.2"));
        assert_eq!(s, at("192.168.1.2"));
        let note = note.unwrap();
        assert!(note.contains("1.1.1.1 didn't answer") && note.contains("192.168.1.2"));
        // Nothing answers: 1.1.1.1 stays, and the note names what was tried.
        let (s, note) = pick_resolver(default, &system, |_| false);
        assert_eq!(s, default);
        assert!(note.unwrap().contains("192.168.1.1, 192.168.1.2"));
        assert_eq!(
            pick_resolver(default, &[], |_| false),
            (default, Some("1.1.1.1 didn't answer.".into()))
        );
    }
}
