use crate::input::Field;
use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net::icmp::{self, EchoStatus};
use crate::net::mac;
use crate::net::{self, TcpState, wol};
use crate::widgets::{self, Action};
use eframe::egui::{self, RichText, Ui};
use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

/// Results (CSV export, the saved log): one row per result, these columns.
pub const COLUMNS: &[&str] = &[
    "target", "mode", "port", "seq", "from", "status", "rtt_ms", "ttl", "bytes",
];

#[derive(PartialEq, Clone, Copy, Debug)]
enum Mode {
    Icmp,
    Tcp,
    /// Wake-on-LAN: the box takes a MAC (or a name the site saw with one),
    /// and Start sends the magic packet instead of pinging.
    Wake,
    /// Path MTU to the host (tools/mtu.rs): the largest packet that
    /// reaches it whole. A run of its own, logged as "Path MTU".
    Mtu,
}

/// What Wake wakes, in `mode`: in Wake, a typed MAC or a name the site saw
/// with one; in ICMP or TCP, only a typed MAC (which switches the tab to
/// Wake on its own, see `auto_mode`).
fn wake_target(
    mode: Mode,
    text: &str,
    known: &[Known],
    nets: &[(Ipv4Addr, u32)],
) -> Option<wol::Target> {
    let typed = wake_of(text, known, nets);
    match mode {
        Mode::Wake => typed.or_else(|| known_wake(text, known, nets)),
        Mode::Icmp | Mode::Tcp | Mode::Mtu => typed,
    }
}

/// The mode after the box changed: typing a MAC turns ICMP, TCP or MTU
/// into Wake, remembering which it was (`back`); once the box stops being a MAC
/// it goes back. Wake picked by hand stays Wake.
fn auto_mode(mode: Mode, back: Option<Mode>, is_mac: bool) -> (Mode, Option<Mode>) {
    match (mode, back, is_mac) {
        (Mode::Icmp | Mode::Tcp | Mode::Mtu, _, true) => (Mode::Wake, Some(mode)),
        (Mode::Wake, Some(prev), false) => (prev, None),
        (m, b, _) => (m, b),
    }
}

/// Wake & wait: a ping this often after the Wake-on-LAN packet...
const WAKE_EVERY: Duration = Duration::from_secs(5);
/// ...for this long. A PC from shutdown takes a minute or two to boot.
const WAKE_FOR: Duration = Duration::from_secs(180);

/// A device the site has seen with a MAC Wake can use: its name (when
/// it has one) and what to wake. From the last sweep, then the Map.
pub type Known = (Option<String>, wol::Target);

/// The box's words: split on spaces, commas and semicolons.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|w| !w.is_empty())
        .collect()
}

/// What the box asks to wake: a MAC typed, optionally with its IP after
/// it ("00:11:32:ab:cd:ef 192.168.1.50"). Only a MAC turns Start into
/// Wake: a name stays a ping, with Wake beside it (`known_wake`). The IP,
/// when not typed, is where the site last saw that MAC.
/// `nets` are the ranges the last sweep covered whole: an address inside
/// one also gets its broadcast, whether or not it answered the sweep.
fn wake_of(text: &str, known: &[Known], nets: &[(Ipv4Addr, u32)]) -> Option<wol::Target> {
    let net = |ip: Option<Ipv4Addr>| ip.and_then(|ip| crate::net::targets::network_of(nets, ip));
    let words = words(text);
    let m = mac::parse_mac(words.first()?)?;
    let seen = known.iter().find(|k| k.1.mac == m).map(|k| k.1);
    let typed = match words.get(1) {
        Some(w) => Some(w.parse::<Ipv4Addr>().ok()?),
        None => None,
    };
    if words.len() > 2 {
        return None;
    }
    let ip = typed.or(seen.and_then(|s| s.ip));
    Some(wol::Target {
        mac: m,
        ip,
        net: net(ip),
    })
}

/// A name the site has already seen with a MAC (any case, `.local` or
/// not): what its Wake button beside Start wakes. Pinging it stays a ping.
fn known_wake(text: &str, known: &[Known], nets: &[(Ipv4Addr, u32)]) -> Option<wol::Target> {
    let net = |ip: Option<Ipv4Addr>| ip.and_then(|ip| crate::net::targets::network_of(nets, ip));
    let words = words(text);
    let first = *words.first()?;
    if words.len() != 1 || first.parse::<IpAddr>().is_ok() || mac::parse_mac(first).is_some() {
        return None;
    }
    let bare = |n: &str| {
        n.trim_end_matches('.')
            .trim_end_matches(".local")
            .to_ascii_lowercase()
    };
    let want = bare(first);
    known
        .iter()
        .find(|(n, _)| n.as_deref().is_some_and(|n| bare(n) == want))
        .map(|k| wol::Target {
            net: net(k.1.ip),
            ..k.1
        })
}

/// Beside Wake: what it will do.
fn wake_hint(t: &wol::Target) -> String {
    let m = mac::fmt(&t.mac);
    match t.ip {
        Some(ip) => format!("Wake-on-LAN to {m}, then wait for {ip}"),
        None => format!("Wake-on-LAN to {m} (no IP known: add it to wait for it)"),
    }
}

/// Log lines kept for display/copy; stats cover the whole run regardless.
const MAX_LINES: usize = 10_000;
const CHART_POINTS: usize = 120;

#[derive(Default)]
struct Stats {
    sent: usize,
    recv: usize,
    sum: f64,
    min: f64,
    max: f64,
}

impl Stats {
    fn add(&mut self, rtt: Option<f64>) {
        self.sent += 1;
        if let Some(r) = rtt {
            if self.recv == 0 || r < self.min {
                self.min = r;
            }
            self.max = self.max.max(r);
            self.sum += r;
            self.recv += 1;
        }
    }

    fn min_avg_max(&self) -> Option<(f64, f64, f64)> {
        (self.recv > 0).then(|| (self.min, self.sum / self.recv as f64, self.max))
    }
}

enum Ev {
    Resolved(IpAddr),
    /// `row` holds the TABLE columns.
    Reply {
        ok: bool,
        rtt: f64,
        text: String,
        row: Vec<String>,
    },
    Error(String),
    /// A line of Wake & wait's own: what went out, and how it ended.
    Note(bool, String),
}

pub struct PingTool {
    host: String,
    mode: Mode,
    /// ICMP or TCP before a typed MAC switched to Wake (see `auto_mode`).
    wake_back: Option<Mode>,
    port: u16,
    count: u32,
    interval_ms: u32,
    timeout_ms: u32,
    size: u16,
    prefer_v6: bool,
    job: Option<Job<Ev>>,
    run_started: Option<String>,
    target: Option<IpAddr>,
    lines: VecDeque<(bool, String)>,
    /// Same replies as `lines`, as table rows.
    rows: VecDeque<Vec<String>>,
    samples: VecDeque<Option<f64>>,
    stats: Stats,
    err: Option<String>,
    /// MTU mode's run: its own job, lines and verdict.
    pub mtu: crate::tools::mtu::Mtu,
}

impl Default for PingTool {
    fn default() -> Self {
        Self {
            host: String::new(),
            mode: Mode::Icmp,
            wake_back: None,
            port: 443,
            count: 0,
            interval_ms: 1000,
            timeout_ms: 1000,
            size: 32,
            prefer_v6: false,
            job: None,
            run_started: None,
            target: None,
            lines: VecDeque::new(),
            rows: VecDeque::new(),
            samples: VecDeque::new(),
            stats: Stats::default(),
            err: None,
            mtu: Default::default(),
        }
    }
}

impl PingTool {
    /// Drain worker messages. Called every frame so results stay current
    /// while another tab is shown.
    pub fn poll(&mut self) -> bool {
        let mtu = self.mtu.poll();
        mtu | pump(&mut self.job, |ev| match ev {
            Ev::Resolved(ip) => self.target = Some(ip),
            Ev::Reply { ok, rtt, text, row } => {
                let rtt = ok.then_some(rtt);
                self.stats.add(rtt);
                push_capped(&mut self.samples, rtt, CHART_POINTS);
                push_capped(&mut self.lines, (ok, text), MAX_LINES);
                push_capped(&mut self.rows, row, MAX_LINES);
            }
            Ev::Error(e) => self.err = Some(e),
            Ev::Note(ok, text) => push_capped(&mut self.lines, (ok, text), MAX_LINES),
        })
    }

    /// The tab. `known` is every device the site has seen with a MAC, for
    /// a name typed in the box to get a Wake button beside Start.
    /// `nets` are the ranges the last sweep covered whole.
    pub fn ui(&mut self, ui: &mut Ui, known: &[Known], nets: &[(Ipv4Addr, u32)]) {
        let running = self.poll();
        if !running {
            let is_mac = wake_of(&self.host, known, nets).is_some();
            (self.mode, self.wake_back) = auto_mode(self.mode, self.wake_back, is_mac);
        }
        let wake = wake_target(self.mode, &self.host, known, nets);

        let mut enter = false;
        // Wraps on a narrow window (docs/dev/ui-layout.md): TCP mode's Port box would
        // be cut off at 620 wide.
        ui.horizontal_wrapped(|ui| {
            let hint = match self.mode {
                Mode::Wake => "MAC to wake (IP after it to wait)",
                Mode::Mtu => "IPv4 host, e.g. one across the VPN",
                _ => "hostname, IP, or a MAC to wake",
            };
            enter |= widgets::field(
                ui,
                "Host",
                Field::Host,
                &mut self.host,
                widgets::MAIN_W,
                hint,
            );
            let act = match (&wake, self.mode) {
                (Some(t), _) if !running => wake_button(ui, t, enter),
                (None, Mode::Wake) if !running => no_wake_button(ui),
                _ => widgets::run_button(ui, running, enter),
            };
            match act {
                Action::Start => match wake {
                    Some(t) => self.wake(ui.ctx(), t),
                    None if self.mode == Mode::Mtu => self.mtu.run(ui.ctx(), &self.host),
                    None => self.start(ui.ctx()),
                },
                Action::Stop => {
                    if let Some(j) = &self.job {
                        j.stop();
                    }
                    self.mtu.stop();
                }
                Action::None => {}
            }
            // The mode tray is one piece a wrapping row can't break: where it
            // won't fit beside the button it starts a row of its own, under
            // the box, and the Port box or Wake's note follows it there.
            // Measured last frame; the first frame guesses.
            let tray_id = ui.id().with("ping mode tray");
            let tray_w = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(tray_id))
                .unwrap_or(TRAY_W);
            let gap = ui.spacing().item_spacing.x;
            if ui.available_size_before_wrap().x >= tray_w + SEP_W + 2.0 * gap {
                ui.separator();
            } else {
                ui.end_row();
                ui.add_space(widgets::LEAD_W);
            }
            let before = self.mode;
            let tray_w = widgets::segmented(ui, |ui| {
                ui.selectable_value(&mut self.mode, Mode::Icmp, "ICMP")
                    .on_hover_text("A classic ping");
                ui.selectable_value(&mut self.mode, Mode::Tcp, "TCP")
                    .on_hover_text("Times a connection to a port, for hosts that drop ICMP");
                ui.selectable_value(&mut self.mode, Mode::Mtu, "MTU")
                    .on_hover_text(
                        "Path MTU: the largest packet that reaches the host whole. Use a host \
                         across a VPN when ping works but RDP, file shares or Outlook hang.",
                    );
                ui.selectable_value(&mut self.mode, Mode::Wake, "Wake")
                    .on_hover_text(
                        "Wake-on-LAN: wakes a computer that's asleep or shut down. Type its MAC \
                     (with its IP after it to wait for it), or a name the last sweep or the Map \
                     saw with a MAC.",
                    );
                ui.min_rect().width()
            });
            ui.ctx().data_mut(|d| d.insert_temp(tray_id, tray_w));
            if self.mode != before {
                // Picked by hand: no going back on its own.
                self.wake_back = None;
            }
            // Wake's note only where it fits on the row: on a narrow window
            // it would wrap to a row of its own, and the button and its
            // tooltip already say it (docs/dev/ui-layout.md: height first).
            let room = ui.available_size_before_wrap().x >= WAKE_NOTE_MIN;
            match (self.mode, &wake) {
                (Mode::Tcp, _) => {
                    widgets::num(ui, "Port", &mut self.port, 1..=65535, "");
                }
                (Mode::Wake, _) if !room => {}
                (Mode::Wake, Some(t)) => {
                    let hint = wake_hint(t);
                    note(ui, &hint).on_hover_text(format!(
                        "{hint}. With an IP (typed after the MAC, or where it was last \
                             seen) it then pings every 5 s for up to 3 minutes."
                    ));
                }
                (Mode::Wake, None) => {
                    note(ui, "Type a MAC, or a name seen with one");
                }
                (Mode::Icmp | Mode::Mtu, _) => {}
            }
        });
        // MTU mode: no options (its sizes and tries are fixed), its own
        // run below.
        if self.mode == Mode::Mtu {
            widgets::error(ui, self.mtu.error());
            ui.separator();
            self.mtu.ui(ui);
            return;
        }
        // Wake & wait's pings are fixed (every 5 s for up to 3 minutes, as
        // its button and note say): the options would be ignored.
        if self.mode != Mode::Wake {
            self.options(ui);
        }
        widgets::error(ui, &self.err);
        ui.separator();

        self.stats_row(ui);
        // No empty graph box before the first reply.
        if !self.samples.is_empty() {
            widgets::latency_chart(ui, self.samples.make_contiguous(), 70.0);
            ui.add_space(4.0);
        }

        if self.lines.is_empty() && !running {
            widgets::empty_state(
                ui,
                "Ping a host",
                "Enter a host and press Enter. ICMP is a classic ping; TCP times a \
                 connection to a port, for hosts that drop ICMP. Count 0 pings until stopped. \
                 Wake sends Wake-on-LAN to a MAC and waits for the device to come up.",
                &[],
            );
            return;
        }
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show_rows(ui, row_h, self.lines.len(), |ui, range| {
                for (ok, line) in self.lines.range(range) {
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

    /// ICMP and TCP's settings, folded under the run row.
    fn options(&mut self, ui: &mut Ui) {
        let summary = self.summary();
        widgets::options(ui, "ping", &summary, |ui| {
            ui.horizontal_wrapped(|ui| {
                widgets::num(ui, "Count", &mut self.count, 0..=100_000, "");
                ui.weak("(0 = until stopped)");
                widgets::num(ui, "Interval", &mut self.interval_ms, 100..=60_000, " ms");
                widgets::num(ui, "Timeout", &mut self.timeout_ms, 100..=30_000, " ms");
                if self.mode == Mode::Icmp {
                    widgets::num(ui, "Size", &mut self.size, 0..=65_500, " B");
                }
                crate::widgets::tick(
                    ui,
                    true,
                    egui::Checkbox::new(&mut self.prefer_v6, "Prefer IPv6"),
                );
            });
        });
    }

    /// The options, folded: how many pings, how often, how long to wait.
    fn summary(&self) -> Vec<String> {
        let mut s = vec![
            match self.count {
                0 => "Until stopped".to_string(),
                1 => "1 ping".to_string(),
                n => format!("{n} pings"),
            },
            format!("every {} ms", self.interval_ms),
            format!("timeout {} ms", self.timeout_ms),
        ];
        if self.mode == Mode::Icmp {
            s.push(format!("{} B", self.size));
        }
        if self.prefer_v6 {
            s.push("IPv6 first".into());
        }
        s
    }

    fn stats_row(&self, ui: &mut Ui) {
        let (sent, recv, mm) = (self.stats.sent, self.stats.recv, self.stats.min_avg_max());
        widgets::status_row(
            ui,
            |ui| {
                if let Some(ip) = self.target {
                    ui.label(RichText::new(ip.to_string()).strong());
                }
                // Nothing sent yet: no counters of nothing.
                if sent > 0 {
                    if self.target.is_some() {
                        ui.separator();
                    }
                    ui.label(format!("Sent {sent}  Received {recv}"));
                    let loss = 100.0 * (sent - recv) as f64 / sent as f64;
                    let c = if loss == 0.0 {
                        widgets::ok()
                    } else if loss < 100.0 {
                        widgets::warn()
                    } else {
                        widgets::bad()
                    };
                    ui.label(RichText::new(format!("Loss {loss:.0}%")).color(c));
                }
                if let Some((min, avg, max)) = mm {
                    ui.separator();
                    ui.label(format!(
                        "Min {}  Avg {}  Max {}",
                        widgets::fmt_ms(min),
                        widgets::fmt_ms(avg),
                        widgets::fmt_ms(max)
                    ));
                }
            },
            |ui| {
                // Wake's lines are worth keeping before any ping.
                ui.add_enabled_ui(self.output().is_some(), |ui| {
                    widgets::save_button(ui, "ping", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );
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
        (self.stats.sent > 0 || !self.lines.is_empty()).then(|| self.report())
    }

    fn report(&self) -> String {
        let mut s: String = self.lines.iter().map(|(_, l)| format!("{l}\n")).collect();
        let (sent, recv, mm) = (self.stats.sent, self.stats.recv, self.stats.min_avg_max());
        if sent > self.lines.len() {
            s = format!("(showing last {} of {sent} replies)\n", self.lines.len()) + &s;
        }
        s += &format!("\nSent {sent}, Received {recv}");
        if let Some((min, avg, max)) = mm {
            s += &format!(
                ", Min {}, Avg {}, Max {}",
                widgets::fmt_ms(min),
                widgets::fmt_ms(avg),
                widgets::fmt_ms(max)
            );
        }
        s
    }

    fn table(&self) -> Option<Table> {
        Some(Table {
            columns: COLUMNS,
            rows: self.rows.iter().cloned().collect(),
        })
    }

    /// `count` ICMP pings to `host`, started from elsewhere (Full scan, the
    /// Map, Subnet Sweep, Results). The tab shows ICMP with that run, not
    /// the TCP, MTU or Wake view it was left on; its count, interval and
    /// Port stay as the user set them.
    pub fn run(&mut self, ctx: &egui::Context, host: &str, count: u32) {
        self.host = host.into();
        self.mode = Mode::Icmp;
        self.wake_back = None;
        self.launch(ctx, Mode::Icmp, count);
    }

    /// `count` ICMP pings to `host` with the tab showing that count (the
    /// user manual's screenshot tour).
    pub fn run_shown(&mut self, ctx: &egui::Context, host: &str, count: u32) {
        self.mode = Mode::Icmp;
        self.count = count;
        self.run(ctx, host, count);
    }

    /// For the screenshot tour: `text` in the box, nothing sent.
    pub fn show_for_shots(&mut self, text: &str) {
        self.host = text.into();
    }

    /// For the screenshot tour: MTU picked, a made-up finished run through
    /// a VPN in it, nothing sent.
    pub fn mtu_for_shots(&mut self) {
        self.mode = Mode::Mtu;
        self.wake_back = None;
        self.host = "10.20.0.5".into();
        self.mtu.sample_for_shots();
    }

    /// For the screenshot tour: Wake picked by hand, `text` in the box,
    /// nothing sent.
    pub fn wake_for_shots(&mut self, text: &str) {
        self.mode = Mode::Wake;
        self.wake_back = None;
        self.host = text.into();
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some() || self.mtu.is_running()
    }

    /// Why the last run stopped short, if it did.
    pub fn error(&self) -> Option<&str> {
        self.err.as_deref()
    }

    fn start(&mut self, ctx: &egui::Context) {
        // Wake never pings by itself here: with nothing to wake its button
        // is greyed out, so Wake reaching this is ICMP's ping. MTU has its
        // own run (`ui`).
        let mode = if matches!(self.mode, Mode::Wake | Mode::Mtu) {
            Mode::Icmp
        } else {
            self.mode
        };
        self.launch(ctx, mode, self.count);
    }

    /// Wake: the Wake-on-LAN packet, then, with an IP known, a ping every
    /// 5 s until it answers ("up after N s") or 3 minutes pass ("no
    /// answer"). Only ever from the tab's own button: Full scan and the
    /// Map's quick runs go through `run`, which never wakes anything.
    fn wake(&mut self, ctx: &egui::Context, t: wol::Target) {
        if !wol::wakeable(&t.mac) {
            self.err = Some(format!(
                "{} is a private, multicast or empty MAC: no network card wakes to it",
                mac::fmt(&t.mac)
            ));
            return;
        }
        self.err = None;
        self.target = None;
        self.lines.clear();
        self.rows.clear();
        self.samples.clear();
        self.stats = Stats::default();
        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            let sent = wol::wake(&t);
            let (text, ok) = wol::report(&t.mac, &sent);
            if !ok {
                return tx.send(Ev::Error(text));
            }
            // The report's "give it a minute, then Ping it" is this run's job.
            let text = text
                .replace(" Give it a minute, then Ping it.", "")
                .replace(" Give it a minute, then Ping it", "");
            // Its directed-broadcast sentence, if any, is already in it.
            tx.send(Ev::Note(true, text));
            let Some(ip) = t.ip else {
                return tx.send(Ev::Note(
                    true,
                    "No IP known to wait for: type it after the MAC to have Wake wait for it, \
                     or Ping it in a minute."
                        .into(),
                ));
            };
            tx.send(Ev::Resolved(IpAddr::V4(ip)));
            tx.send(Ev::Note(
                true,
                format!("Waiting for {ip}: a ping every 5 s for up to 3 minutes."),
            ));
            let t0 = Instant::now();
            let mut seq = 0;
            while !tx.cancelled() {
                seq += 1;
                let tick = Instant::now();
                // Nothing has answered yet: a send this computer refuses
                // would only count down the 3 minutes.
                let ev = match icmp_ping(IpAddr::V4(ip), seq, 32, 1000, false) {
                    Ok(ev) => ev,
                    Err(e) => return tx.send(Ev::Error(e)),
                };
                let up = matches!(ev, Ev::Reply { ok: true, .. });
                tx.send(ev);
                let secs = t0.elapsed().as_secs();
                if up {
                    return tx.send(Ev::Note(true, format!("{ip} is up after {secs} s.")));
                }
                if t0.elapsed() + WAKE_EVERY > WAKE_FOR {
                    return tx.send(Ev::Note(false, wake_gave_up(ip, secs)));
                }
                tx.sleep(WAKE_EVERY.saturating_sub(tick.elapsed()));
            }
        }));
    }

    fn launch(&mut self, ctx: &egui::Context, mode: Mode, count: u32) {
        // A host that won't read leaves the last run as it was.
        let target = match crate::input::host(&self.host) {
            Ok(t) => t,
            Err(e) => return self.err = Some(e),
        };
        self.err = None;
        self.target = None;
        self.lines.clear();
        self.rows.clear();
        self.samples.clear();
        self.stats = Stats::default();
        // A port typed with the host (host:8443, a link) is the one TCP times.
        if let Some(p) = target.port
            && mode == Mode::Tcp
        {
            self.port = p;
        }
        let host = target.host;
        let (port, size, v6) = (self.port, self.size, self.prefer_v6);
        let interval = Duration::from_millis(self.interval_ms as u64);
        let timeout = self.timeout_ms;

        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            let ip = match net::resolve(&host, v6) {
                Ok(ip) => ip,
                Err(e) => return tx.send(Ev::Error(format!("could not resolve {host}: {e}"))),
            };
            tx.send(Ev::Resolved(ip));
            let mut seq = 0u32;
            let mut answered = false;
            while !tx.cancelled() && (count == 0 || seq < count) {
                seq += 1;
                let t0 = Instant::now();
                let ev = match mode {
                    Mode::Icmp | Mode::Wake | Mode::Mtu => {
                        match icmp_ping(ip, seq, size, timeout, answered) {
                            Ok(ev) => ev,
                            Err(e) => return tx.send(Ev::Error(e)),
                        }
                    }
                    Mode::Tcp => tcp_line(SocketAddr::new(ip, port), seq, timeout),
                };
                answered |= matches!(ev, Ev::Reply { ok: true, .. });
                tx.send(ev);
                if count == 0 || seq < count {
                    tx.sleep(interval.saturating_sub(t0.elapsed()));
                }
            }
        }));
    }
}

/// Wake's button, in Start's place: "Wake & wait" when there's an IP to
/// wait for.
fn wake_button(ui: &mut Ui, t: &wol::Target, enter: bool) -> Action {
    let m = mac::fmt(&t.mac);
    let (label, tip) = match t.ip {
        Some(ip) => (
            "▶ Wake & wait",
            format!(
                "Send Wake-on-LAN to {m}, then ping {ip} every 5 s for up to 3 minutes (Enter)"
            ),
        ),
        None => (
            "▶ Wake",
            format!("Send Wake-on-LAN to {m} (Enter). Type its IP after the MAC to wait for it."),
        ),
    };
    if ui.add(widgets::primary(label)).on_hover_text(tip).clicked() || enter {
        Action::Start
    } else {
        Action::None
    }
}

/// The room Wake's note beside the mode switch needs before it shows.
const WAKE_NOTE_MIN: f32 = 140.0;
/// The mode tray's width before it has been drawn once, and the
/// separator's before it.
const TRAY_W: f32 = 230.0;
const SEP_W: f32 = 6.0;

/// Wake's note beside the mode switch, cut with … to the room left on the
/// row: a label sized to the rest of the row truncates instead of wrapping
/// to a row of its own.
fn note(ui: &mut Ui, text: &str) -> egui::Response {
    // What's left of this row: in a wrapping row available_width() is the
    // whole row, so a label that size wraps to the next.
    let w = ui.available_size_before_wrap().x;
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui(egui::vec2(w, h), |ui| {
        ui.add(egui::Label::new(RichText::new(text).weak()).truncate())
    })
    .inner
}

/// Wake's button with nothing to wake yet: greyed out, saying what to type.
fn no_wake_button(ui: &mut Ui) -> Action {
    ui.add_enabled(false, widgets::primary("▶ Wake"))
        .on_disabled_hover_text(
            "Type a MAC (with its IP after it to wait for it), or a name the last sweep or \
             the Map saw with a MAC",
        );
    Action::None
}

/// How Wake & wait ends when nothing answered.
fn wake_gave_up(ip: Ipv4Addr, secs: u64) -> String {
    format!(
        "No answer from {ip} after {secs} s. It may not have woken (Wake-on-LAN off in its \
         BIOS or network card, a Wi-Fi adapter, Windows Fast Startup), it may drop ping, or \
         the packet didn't reach its network."
    )
}

/// An error with no reply behind it is this computer's (no ping program, a
/// send refused by a firewall here, a packet bigger than its own link):
/// every later ping would fail the same way, which reads as loss on the
/// network. As Traceroute does, the run stops and says so.
fn local_error(r: &icmp::EchoResult) -> Option<&str> {
    match &r.status {
        EchoStatus::Error(m) if r.from.is_none() => Some(m),
        _ => None,
    }
}

/// Why a run stopped on this computer's error `m`.
fn stopped_here(m: &str) -> String {
    format!("stopped: {m}. That's this computer, not the network")
}

/// One ICMP ping: its line and row, or, before anything has answered
/// (`answered`), this computer's error that stops the run (not a lost
/// ping). After a reply, an error is a line like any other: the link went
/// away mid-run.
fn icmp_ping(ip: IpAddr, seq: u32, size: u16, timeout: u32, answered: bool) -> Result<Ev, String> {
    let r = icmp::echo(ip, 128, timeout, size);
    match local_error(&r) {
        Some(m) if !answered => Err(stopped_here(m)),
        _ => Ok(icmp_ev(ip, seq, size, &r)),
    }
}

fn icmp_ev(ip: IpAddr, seq: u32, size: u16, r: &icmp::EchoResult) -> Ev {
    let from = r.from.map_or_else(|| ip.to_string(), |a| a.to_string());
    let (ok, text) = match &r.status {
        EchoStatus::Reply => {
            let ttl = r.ttl.map(|t| format!(" ttl={t}")).unwrap_or_default();
            (
                true,
                format!(
                    "#{seq:<5} reply from {from}: bytes={size} time={}{ttl}",
                    widgets::fmt_ms(r.rtt_ms)
                ),
            )
        }
        EchoStatus::Timeout => (false, format!("#{seq:<5} request timed out")),
        EchoStatus::TtlExpired => (false, format!("#{seq:<5} {from}: TTL expired in transit")),
        EchoStatus::Unreachable(m) => (false, format!("#{seq:<5} {from}: {m}")),
        EchoStatus::Error(m) => (false, format!("#{seq:<5} error: {m}")),
    };
    let status = match &r.status {
        EchoStatus::Reply => "reply".to_string(),
        EchoStatus::Timeout => "timeout".into(),
        EchoStatus::TtlExpired => "ttl expired".into(),
        EchoStatus::Unreachable(m) => format!("unreachable: {m}"),
        EchoStatus::Error(m) => format!("error: {m}"),
    };
    let row = vec![
        ip.to_string(),
        "ICMP".into(),
        String::new(),
        seq.to_string(),
        r.from.map(|a| a.to_string()).unwrap_or_default(),
        status,
        if ok { log::ms(r.rtt_ms) } else { String::new() },
        log::cell(r.ttl),
        size.to_string(),
    ];
    Ev::Reply {
        ok,
        rtt: r.rtt_ms,
        text,
        row,
    }
}

fn tcp_line(addr: SocketAddr, seq: u32, timeout: u32) -> Ev {
    let (state, ms) = net::tcp_probe(addr, Duration::from_millis(timeout as u64));
    let (ok, text) = match &state {
        TcpState::Open => (
            true,
            format!("#{seq:<5} connected to {addr} time={}", widgets::fmt_ms(ms)),
        ),
        TcpState::Closed => (false, format!("#{seq:<5} {addr} refused (port closed)")),
        TcpState::Filtered => (false, format!("#{seq:<5} {addr} timed out (filtered?)")),
        TcpState::Error(e) => (false, format!("#{seq:<5} {addr} error: {e}")),
    };
    let status = match &state {
        TcpState::Open => "open".to_string(),
        TcpState::Closed => "closed".into(),
        TcpState::Filtered => "filtered".into(),
        TcpState::Error(e) => format!("error: {e}"),
    };
    let row = vec![
        addr.ip().to_string(),
        "TCP".into(),
        addr.port().to_string(),
        seq.to_string(),
        String::new(),
        status,
        if ok { log::ms(ms) } else { String::new() },
        String::new(),
        String::new(),
    ];
    Ev::Reply {
        ok,
        rtt: ms,
        text,
        row,
    }
}

fn push_capped<T>(q: &mut VecDeque<T>, v: T, cap: usize) {
    if q.len() == cap {
        q.pop_front();
    }
    q.push_back(v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folded_options_say_how_the_next_ping_goes() {
        let mut t = PingTool::default();
        assert_eq!(
            t.summary(),
            ["Until stopped", "every 1000 ms", "timeout 1000 ms", "32 B"]
        );
        t.count = 4;
        t.mode = Mode::Tcp;
        t.prefer_v6 = true;
        // TCP sends no payload: no size.
        assert_eq!(
            t.summary(),
            ["4 pings", "every 1000 ms", "timeout 1000 ms", "IPv6 first"]
        );
    }

    /// A ping started elsewhere shows as what it is, ICMP, and leaves the
    /// tab's own settings (count, port) as they were.
    #[test]
    fn a_full_scan_ping_leaves_the_tab_settings() {
        let ctx = egui::Context::default();
        let mut t = PingTool {
            mode: Mode::Tcp,
            port: 8443,
            count: 0,
            ..Default::default()
        };
        t.run(&ctx, "127.0.0.1", 1);
        assert!((t.mode == Mode::Icmp, t.count, t.port) == (true, 0, 8443));
        assert_eq!(t.host, "127.0.0.1");
        if let Some(j) = &t.job {
            j.stop();
        }
    }

    #[test]
    fn a_mac_is_woken_and_a_known_name_stays_a_ping() {
        use crate::net::mac::Mac;
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let m: Mac = [0x00, 0x11, 0x32, 0xAB, 0xCD, 0xEF];
        let known: Vec<Known> = vec![(
            Some("FRONTDESK-PC".into()),
            wol::Target {
                mac: m,
                ip: Some(ip("10.20.0.5")),
                net: Some((ip("10.20.0.0"), 24)),
            },
        )];
        let nets = [(ip("10.20.0.0"), 24)];
        // A MAC alone: where the site last saw it, with its swept network.
        let t = wake_of("00:11:32:ab:cd:ef", &known, &nets).unwrap();
        assert_eq!(
            (t.ip, t.net),
            (Some(ip("10.20.0.5")), Some((ip("10.20.0.0"), 24)))
        );
        // A MAC and an IP typed: that IP; outside the swept range, so no network.
        let t = wake_of("00-11-32-AB-CD-EF 192.168.1.50", &known, &nets).unwrap();
        assert_eq!((t.ip, t.net), (Some(ip("192.168.1.50")), None));
        // A sleeping PC didn't answer the sweep, but its address is in the
        // swept range: that range's broadcast too.
        let t = wake_of("00:11:32:00:00:09 10.20.0.50", &known, &nets).unwrap();
        assert_eq!(t.net, Some((ip("10.20.0.0"), 24)));
        // A MAC never seen: nothing to wait for.
        let t = wake_of("00:11:32:00:00:01", &known, &nets).unwrap();
        assert_eq!((t.mac[5], t.ip), (1, None));
        // A name the site saw with a MAC stays a ping (Start pings the
        // gateway or a server by name, TCP mode and all)...
        for text in ["frontdesk-pc.local", "FRONTDESK-PC"] {
            assert_eq!(wake_of(text, &known, &nets), None, "{text}");
        }
        // ...with Wake beside Start: any case, .local or not.
        let t = known_wake("frontdesk-pc.local", &known, &nets).unwrap();
        assert_eq!((t.mac, t.net), (m, Some((ip("10.20.0.0"), 24))));
        assert_eq!(known_wake("FRONTDESK-PC", &known, &nets).unwrap().mac, m);
        // A MAC is Start's own Wake, not the extra button.
        assert_eq!(known_wake("00:11:32:ab:cd:ef", &known, &nets), None);
        // Everything else is a ping, with no Wake beside it.
        for text in [
            "10.20.0.5",
            "example.com",
            "FRONTDESK-PC 1",
            "00:11:32:ab:cd:ef x",
            "",
        ] {
            assert_eq!(wake_of(text, &known, &nets), None, "{text}");
            assert_eq!(known_wake(text, &known, &nets), None, "{text}");
        }
        assert!(wake_hint(&wake_of("00:11:32:00:00:01", &known, &nets).unwrap()).contains("no IP"));
        assert!(wake_gave_up(ip("10.20.0.5"), 180).contains("Fast Startup"));
    }

    /// Wake is a mode beside ICMP and TCP: a typed MAC picks it on its own
    /// and goes back once the box isn't a MAC; picked by hand it stays.
    /// In Wake a known name wakes; in ICMP or TCP it's pinged.
    #[test]
    fn wake_is_a_mode_a_typed_mac_picks_it() {
        use crate::net::mac::Mac;
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let m: Mac = [0x00, 0x11, 0x32, 0xAB, 0xCD, 0xEF];
        let known: Vec<Known> = vec![(
            Some("FRONTDESK-PC".into()),
            wol::Target {
                mac: m,
                ip: Some(ip("192.0.2.5")),
                net: None,
            },
        )];
        // A typed MAC switches ICMP or TCP to Wake, remembering which...
        assert_eq!(
            auto_mode(Mode::Icmp, None, true),
            (Mode::Wake, Some(Mode::Icmp))
        );
        assert_eq!(
            auto_mode(Mode::Tcp, None, true),
            (Mode::Wake, Some(Mode::Tcp))
        );
        // ...stays while it's a MAC, and goes back when it isn't.
        assert_eq!(
            auto_mode(Mode::Wake, Some(Mode::Tcp), true),
            (Mode::Wake, Some(Mode::Tcp))
        );
        assert_eq!(
            auto_mode(Mode::Wake, Some(Mode::Tcp), false),
            (Mode::Tcp, None)
        );
        // Wake picked by hand stays, whatever is typed.
        assert_eq!(auto_mode(Mode::Wake, None, false), (Mode::Wake, None));
        assert_eq!(auto_mode(Mode::Icmp, None, false), (Mode::Icmp, None));

        // In Wake, a typed MAC or a known name; in ICMP/TCP, only a MAC.
        let nets = [];
        assert_eq!(
            wake_target(Mode::Wake, "frontdesk-pc", &known, &nets).map(|t| t.mac),
            Some(m)
        );
        assert_eq!(wake_target(Mode::Icmp, "frontdesk-pc", &known, &nets), None);
        assert_eq!(wake_target(Mode::Tcp, "frontdesk-pc", &known, &nets), None);
        assert_eq!(
            wake_target(Mode::Icmp, "00:11:32:ab:cd:ef", &known, &nets).map(|t| t.ip),
            Some(Some(ip("192.0.2.5")))
        );
        // An address or an unknown name has nothing to wake: Wake's button
        // is greyed out.
        assert_eq!(wake_target(Mode::Wake, "192.0.2.9", &known, &nets), None);
        assert_eq!(wake_target(Mode::Wake, "printer-9", &known, &nets), None);
    }

    /// Full scan and the Map ping through `run`: a MAC there is a host
    /// that won't resolve, never a Wake-on-LAN packet.
    #[test]
    fn run_never_wakes() {
        let ctx = egui::Context::default();
        let mut t = PingTool::default();
        t.run(&ctx, "00:11:32:ab:cd:ef", 1);
        let end = Instant::now() + Duration::from_secs(10);
        while t.poll() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(t.lines.iter().all(|(_, l)| !l.contains("Wake-on-LAN")));
    }

    #[test]
    fn stats_track_whole_run() {
        let mut s = Stats::default();
        for r in [None, Some(5.0), Some(1.0), None, Some(3.0)] {
            s.add(r);
        }
        assert_eq!((s.sent, s.recv), (5, 3));
        assert_eq!(s.min_avg_max(), Some((1.0, 3.0, 5.0)));
        assert_eq!(Stats::default().min_avg_max(), None);
    }

    #[test]
    fn rows_match_columns() {
        let cols = PingTool::default().table().unwrap().columns.len();
        let addr = SocketAddr::from(([127, 0, 0, 1], 1));
        let Ev::Reply { row, .. } = tcp_line(addr, 1, 200) else {
            panic!("expected a reply");
        };
        assert_eq!(row.len(), cols);
        let Ev::Reply { row, .. } = icmp_ev(addr.ip(), 1, 32, &icmp::echo(addr.ip(), 128, 200, 32))
        else {
            panic!("expected a reply");
        };
        assert_eq!(row.len(), cols);
    }

    /// An error from no one is this computer's: before any reply it stops
    /// the run (as Traceroute does) instead of counting as loss.
    #[test]
    fn a_send_this_computer_refuses_stops_the_run() {
        let echo = |from: Option<IpAddr>, status| icmp::EchoResult {
            from,
            rtt_ms: 0.0,
            ttl: None,
            status,
            mtu: None,
        };
        let refused = echo(
            None,
            EchoStatus::Error("not sent: blocked by a firewall on this computer".into()),
        );
        assert_eq!(
            local_error(&refused),
            Some("not sent: blocked by a firewall on this computer")
        );
        assert!(stopped_here("ping not found").ends_with("That's this computer, not the network"));
        // A router's answer, a timeout or an unreachable is the network's.
        let router = Some(IpAddr::from([192, 0, 2, 1]));
        for r in [
            echo(router, EchoStatus::Error("ICMP type 12 code 0".into())),
            echo(None, EchoStatus::Timeout),
            echo(
                None,
                EchoStatus::Unreachable("network is unreachable".into()),
            ),
            echo(router, EchoStatus::Reply),
        ] {
            assert_eq!(local_error(&r), None, "{r:?}");
        }
    }

    #[test]
    fn capped_queue_drops_oldest() {
        let mut q = VecDeque::new();
        for i in 0..5 {
            push_capped(&mut q, i, 3);
        }
        assert_eq!(q, [2, 3, 4]);
    }
}
