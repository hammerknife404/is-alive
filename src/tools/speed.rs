use crate::job::{Job, Tx, pump};
use crate::log::{self, Table};
use crate::net::speed::{self, Dir, Latency, Meta, Server, Transfer};
use crate::net::{self, TcpState, icmp};
use crate::widgets::{self, Action};
use eframe::egui::{self, Color32, RichText, Ui};
use std::net::{IpAddr, SocketAddr};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Results (CSV export, the saved log): one row per result, these columns.
pub const COLUMNS: &[&str] = &[
    "server",
    "ip",
    "phase",
    "mbps",
    "mb",
    "seconds",
    "streams",
    "probe",
    "probes",
    "lost",
    "latency_avg_ms",
    "latency_min_ms",
    "latency_max_ms",
    "jitter_ms",
    "loss_pct",
    "added_ms",
    "mos",
];

/// Probes at idle, and the spacing of every probe: 10 a second, enough
/// samples for jitter without looking like a flood.
const IDLE_PROBES: usize = 40;
const PROBE_EVERY: Duration = Duration::from_millis(100);
/// ICMP probes with no reply at all before switching to TCP.
const ICMP_TRIES: usize = 4;
/// Under load a reply can sit in a bloated queue for a long time: count
/// it as latency, not loss.
const IDLE_TIMEOUT_MS: u32 = 1000;
const LOADED_TIMEOUT_MS: u32 = 2000;
const BLOCKED_HINT: &str = "Web filters (SonicWall CFS, DNS filtering) often block speed test \
sites; a 403 or 429 can also be the server's own limit: pick another from Servers ▾ (Download \
or Upload), or wait a minute.";
/// The link box under Download or Upload, Servers ▾ beside it, and the
/// separator before them: what the run row needs to keep them on it.
const URL_W: f32 = 240.0;
const SERVERS_W: f32 = 96.0;
const SEP_W: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Idle,
    Down,
    Up,
}

impl Phase {
    const ALL: [Phase; 3] = [Phase::Idle, Phase::Down, Phase::Up];

    fn name(self) -> &'static str {
        match self {
            Phase::Idle => "Idle",
            Phase::Down => "Download",
            Phase::Up => "Upload",
        }
    }

    fn ing(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Down => "downloading",
            Phase::Up => "uploading",
        }
    }

    fn i(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Method {
    Icmp,
    Tcp,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Method::Icmp => "ICMP",
            Method::Tcp => "TCP 443",
        }
    }
}

#[derive(Clone, Copy)]
struct Throughput {
    mbps: f64,
    bytes: u64,
}

enum Ev {
    Resolved(IpAddr),
    Meta(Meta),
    /// ICMP got nothing back: latency is by TCP connect from here on.
    Method(Method),
    Phase(Phase),
    Probe(Phase, Option<f64>),
    /// Mbps over the last second, for the live chart and figure; from the
    /// end of the warm-up, so the chart shows what the result measures.
    Rate(Phase, f64),
    Done(Phase, Throughput),
    /// Nothing got through: its probes weren't under load, so they're dropped.
    Failed(Phase, String),
    /// Worth knowing about the run (IPv6 broken, so it ran over IPv4).
    Note(String),
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Level {
    Ok,
    Warn,
    Bad,
}

impl Level {
    fn color(self) -> Color32 {
        match self {
            Level::Ok => widgets::ok(),
            Level::Warn => widgets::warn(),
            Level::Bad => widgets::bad(),
        }
    }

    /// Within the target, within twice it, or beyond.
    fn of(v: f64, target: f64) -> Self {
        if v <= target {
            Level::Ok
        } else if v <= 2.0 * target {
            Level::Warn
        } else {
            Level::Bad
        }
    }

    fn of_mos(m: f64) -> Self {
        if m >= 4.03 {
            Level::Ok
        } else if m >= 3.6 {
            Level::Warn
        } else {
            Level::Bad
        }
    }

    fn of_grade(g: &str) -> Self {
        match g {
            "A+" | "A" => Level::Ok,
            "B" | "C" => Level::Warn,
            _ => Level::Bad,
        }
    }
}

/// What the test runs against.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Pick {
    Cloudflare,
    /// Download the file at `file_url` (the default: Cloudflare's download).
    #[default]
    File,
    /// Upload to `upload_url`.
    Upload,
}

pub struct SpeedTool {
    pick: Pick,
    /// A large file to download instead of Cloudflare.
    file_url: String,
    /// Somewhere to POST to instead of Cloudflare.
    upload_url: String,
    secs: u32,
    streams: usize,
    down: bool,
    up: bool,
    job: Option<Job<Ev>>,
    run_started: Option<String>,
    /// Duration and streams of the run on screen.
    ran: (u32, usize),
    /// Host the run on screen tested against.
    ran_host: String,
    ip: Option<IpAddr>,
    meta: Option<Meta>,
    method: Method,
    phase: Option<(Phase, Instant)>,
    /// Per phase, indexed by `Phase::i`.
    probes: [Vec<Option<f64>>; 3],
    rates: [Vec<f64>; 3],
    results: [Option<Throughput>; 3],
    warns: Vec<String>,
    err: Option<String>,
}

impl Default for SpeedTool {
    fn default() -> Self {
        Self {
            pick: Pick::File,
            file_url: speed::DEFAULT_FILE.into(),
            upload_url: String::new(),
            secs: 10,
            streams: 4,
            down: true,
            up: true,
            job: None,
            run_started: None,
            ran: (10, 4),
            ran_host: speed::HOST.into(),
            ip: None,
            meta: None,
            method: Method::Icmp,
            phase: None,
            probes: Default::default(),
            rates: Default::default(),
            results: [None; 3],
            warns: Vec::new(),
            err: None,
        }
    }
}

impl SpeedTool {
    /// Drain worker messages. Called every frame so results stay current
    /// while another tab is shown.
    pub fn poll(&mut self) -> bool {
        let running = pump(&mut self.job, |ev| match ev {
            Ev::Resolved(ip) => self.ip = Some(ip),
            Ev::Meta(m) => self.meta = Some(m),
            Ev::Method(m) => {
                self.method = m;
                self.probes[Phase::Idle.i()].clear();
            }
            Ev::Phase(p) => self.phase = Some((p, Instant::now())),
            Ev::Probe(p, s) => self.probes[p.i()].push(s),
            Ev::Rate(p, r) => self.rates[p.i()].push(r),
            Ev::Done(p, t) => self.results[p.i()] = Some(t),
            Ev::Failed(p, w) => {
                self.probes[p.i()].clear();
                self.rates[p.i()].clear();
                self.warns.push(w);
            }
            Ev::Note(w) => self.warns.push(w),
            Ev::Error(e) => self.err = Some(e),
        });
        if !running {
            self.phase = None;
        }
        running
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let running = self.poll();

        // Server, its choice, then ▶ Start, in the same place whichever is
        // picked; the link and Servers ▾ after it, on a row of their own
        // under the choice when they don't fit beside it.
        let mut enter = false;
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!running, |ui| {
                widgets::lead(ui, "Server");
                widgets::segmented(ui, |ui| {
                    ui.selectable_value(&mut self.pick, Pick::Cloudflare, "Cloudflare")
                        .on_hover_text(
                            "speed.cloudflare.com: download and upload from the nearest data \
                             centre, with its name and the ISP",
                        );
                    ui.selectable_value(&mut self.pick, Pick::File, "Download")
                        .on_hover_text(
                            "Download a file: any large file's direct link. Download only; \
                             latency goes to 1.1.1.1.",
                        );
                    ui.selectable_value(&mut self.pick, Pick::Upload, "Upload")
                        .on_hover_text(
                            "Upload to a URL that accepts and discards uploads: your own \
                             server, or a LibreSpeed server's …/backend/empty.php. Upload \
                             only; latency goes to 1.1.1.1. Useful when Cloudflare is \
                             rate-limiting you.",
                        );
                });
            });
            match widgets::run_button(ui, running, enter) {
                Action::Start => self.run(ui.ctx()),
                Action::Stop => self.job.as_ref().map_or((), Job::stop),
                Action::None => {}
            }
            if self.pick == Pick::Cloudflare {
                return;
            }
            let gap = ui.spacing().item_spacing.x;
            if ui.available_size_before_wrap().x >= URL_W + SERVERS_W + SEP_W + 3.0 * gap {
                ui.separator();
            } else {
                ui.end_row();
                ui.add_space(widgets::LEAD_W);
            }
            ui.add_enabled_ui(!running, |ui| match self.pick {
                Pick::File => {
                    let r = widgets::line(
                        ui,
                        crate::input::Field::Url,
                        &mut self.file_url,
                        URL_W,
                        "https://host/100MB.bin",
                    )
                    .on_hover_text("The file's direct link. 1 GB or more works best. Enter starts the test.");
                    enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    servers(ui, speed::DOWNLOADS, &mut self.file_url);
                }
                Pick::Upload => {
                    let r = widgets::line(
                        ui,
                        crate::input::Field::Url,
                        &mut self.upload_url,
                        URL_W,
                        "https://host/backend/empty.php",
                    )
                    .on_hover_text(
                        "Where to POST. It must answer 2xx and throw the data away; about 25 \
                         MB goes per request, repeated for the test's duration. Enter starts the test.",
                    );
                    enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    servers(ui, speed::UPLOADS, &mut self.upload_url);
                }
                Pick::Cloudflare => {}
            });
        });
        // The link's Enter: the run button is drawn before the link.
        if enter && !running {
            self.run(ui.ctx());
        }
        let mut summary = vec![
            format!("{} s each way", self.secs),
            format!("{} streams", self.streams),
        ];
        match (self.down, self.up) {
            (true, false) => summary.push("download only".into()),
            (false, true) => summary.push("upload only".into()),
            _ => {}
        }
        widgets::options(ui, "speed", &summary, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!running, |ui| {
                    widgets::lead(ui, "Duration");
                    ui.add(
                        egui::DragValue::new(&mut self.secs)
                            .range(5..=60)
                            .suffix(" s"),
                    )
                    .on_hover_text("Per direction");
                    ui.label("Streams");
                    ui.add(egui::DragValue::new(&mut self.streams).range(1..=16))
                        .on_hover_text("Parallel connections. 4 suits most lines");
                    crate::widgets::tick(
                        ui,
                        self.pick != Pick::Upload,
                        egui::Checkbox::new(&mut self.down, "Download"),
                    )
                    .on_disabled_hover_text("An upload URL can't measure download");
                    crate::widgets::tick(
                        ui,
                        self.pick != Pick::File,
                        egui::Checkbox::new(&mut self.up, "Upload"),
                    )
                    .on_disabled_hover_text("A file download can't measure upload");
                });
            });
        });
        for w in &self.warns {
            widgets::warning(ui, w);
        }
        widgets::error(ui, &self.err);
        ui.separator();
        widgets::status_row(
            ui,
            |ui| {
                if self.has_results() {
                    ui.label(RichText::new(&self.ran_host).strong());
                    for p in [Phase::Down, Phase::Up] {
                        if let Some(r) = self.results[p.i()] {
                            ui.separator();
                            ui.label(format!("{} {}", p.name(), speed::fmt_rate(r.mbps)));
                        }
                    }
                }
            },
            |ui| {
                ui.add_enabled_ui(self.has_results(), |ui| {
                    widgets::save_button(ui, "speed", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );

        if !self.has_results() && !running {
            widgets::empty_state(
                ui,
                "Test this connection",
                "Press Start. Measures latency, then download and upload under load, and grades the line for VoIP. It fills the line while it runs.",
                &[],
            );
            return;
        }
        let place = self.place();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // Where the test ran and how latency was measured: about
                // the result, so with it rather than in the toolbar.
                if !place.is_empty() {
                    ui.weak(place.join("  ·  "));
                    ui.add_space(2.0);
                }
                self.tiles(ui);
                if running {
                    self.progress(ui);
                }
                if self.rates.iter().any(|r| !r.is_empty()) {
                    ui.add_space(4.0);
                    rate_chart(ui, &self.rates, 70.0);
                }
                let all: Vec<Option<f64>> = self.probes.concat();
                if !all.is_empty() {
                    ui.add_space(4.0);
                    widgets::latency_chart(ui, &all, 60.0);
                }
                ui.add_space(6.0);
                self.latency_grid(ui);
                ui.add_space(6.0);
                for (level, text) in self.findings() {
                    ui.label(RichText::new(text).color(level.color()));
                }
                ui.add_space(4.0);
                ui.weak(targets_note());
            });
    }

    /// Cloudflare IAD (Ashburn), ISP …, latency by ICMP to …
    fn place(&self) -> Vec<String> {
        let mut parts = Vec::new();
        let Some(ip) = self.ip else { return parts };
        if let Some(m) = &self.meta {
            if let Some(c) = &m.colo {
                parts.push(match &m.city {
                    Some(city) => format!("Cloudflare {c} ({city})"),
                    None => format!("Cloudflare {c}"),
                });
            }
            if let Some(isp) = &m.isp {
                parts.push(match m.asn {
                    Some(n) => format!("ISP {isp} (AS{n})"),
                    None => format!("ISP {isp}"),
                });
            }
        }
        parts.push(format!("latency by {} to {ip}", self.method.name()));
        parts
    }

    fn latency(&self, p: Phase) -> Option<Latency> {
        Latency::of(&self.probes[p.i()])
    }

    /// The loaded phase with the most added latency, and how much.
    fn worst_loaded(&self) -> Option<(Phase, Latency, f64)> {
        let idle = self.latency(Phase::Idle)?;
        [Phase::Down, Phase::Up]
            .into_iter()
            .filter_map(|p| self.latency(p).map(|l| (p, l, l.avg - idle.avg)))
            .max_by(|a, b| a.2.total_cmp(&b.2))
    }

    fn tiles(&self, ui: &mut Ui) {
        let idle = self.latency(Phase::Idle);
        let worst = self.worst_loaded();
        // The loaded phase with the worst value of each figure.
        let loaded = |f: fn(&Latency) -> f64| {
            [Phase::Down, Phase::Up]
                .into_iter()
                .filter_map(|p| self.latency(p).as_ref().map(f))
                .reduce(f64::max)
        };
        ui.horizontal_wrapped(|ui| {
            for p in [Phase::Down, Phase::Up] {
                let (value, sub) = match self.results[p.i()] {
                    Some(t) => (speed::fmt_rate(t.mbps), speed::fmt_bytes(t.bytes)),
                    None if self.phase.is_some_and(|(q, _)| q == p) => {
                        match self.rates[p.i()].last() {
                            Some(&now) => (speed::fmt_rate(now), "measuring…".into()),
                            None => ("—".into(), "warming up…".into()),
                        }
                    }
                    None => ("—".into(), String::new()),
                };
                tile(ui, p.name(), value, sub, None);
            }
            let fig = |v: Option<f64>, fmt: fn(f64) -> String| v.map_or_else(|| "—".into(), fmt);
            let sub = |v: Option<f64>, fmt: fn(f64) -> String| {
                v.map(|v| format!("loaded {}", fmt(v))).unwrap_or_default()
            };
            let pct = |v: f64| format!("{v:.1}%");
            let lat = idle.map(|l| l.avg);
            tile(
                ui,
                "Latency",
                fig(lat, widgets::fmt_ms),
                sub(loaded(|l| l.avg), widgets::fmt_ms),
                lat.map(|v| Level::of(v, speed::VOIP_LATENCY_MS)),
            );
            let jit = idle.map(|l| l.jitter);
            tile(
                ui,
                "Jitter",
                fig(jit, widgets::fmt_ms),
                sub(loaded(|l| l.jitter), widgets::fmt_ms),
                jit.map(|v| Level::of(v, speed::VOIP_JITTER_MS)),
            );
            let loss = idle.map(|l| l.loss_pct());
            tile(
                ui,
                "Loss",
                fig(loss, pct),
                sub(loaded(Latency::loss_pct), pct),
                loss.map(|v| Level::of(v, speed::VOIP_LOSS_PCT)),
            );
            let mos = idle.map(|l| l.mos());
            tile(
                ui,
                "VoIP MOS",
                fig(mos, |m| format!("{m:.2}")),
                mos.map(|m| match worst {
                    Some((_, l, _)) => format!("{}, loaded {:.2}", speed::mos_label(m), l.mos()),
                    None => speed::mos_label(m).into(),
                })
                .unwrap_or_default(),
                mos.map(Level::of_mos),
            );
            if let Some((_, _, added)) = worst {
                let g = speed::bloat_grade(added);
                tile(
                    ui,
                    "Bufferbloat",
                    g.into(),
                    format!("+{} under load", widgets::fmt_ms(added.max(0.0))),
                    Some(Level::of_grade(g)),
                );
            }
        });
    }

    fn progress(&self, ui: &mut Ui) {
        let Some((p, since)) = self.phase else { return };
        let (frac, text) = match p {
            Phase::Idle => {
                let n = self.probes[p.i()].len();
                (
                    n as f32 / IDLE_PROBES as f32,
                    format!("Latency at idle  {n} / {IDLE_PROBES}"),
                )
            }
            _ => {
                let t = since.elapsed().as_secs_f32();
                let total = self.ran.0 as f32;
                (
                    t / total,
                    format!("{}  {:.0} / {total:.0} s", p.name(), t.min(total)),
                )
            }
        };
        ui.add_space(4.0);
        ui.add(egui::ProgressBar::new(frac.min(1.0)).text(text));
    }

    fn latency_grid(&self, ui: &mut Ui) {
        let idle = self.latency(Phase::Idle);
        egui::Grid::new("speed_latency")
            .num_columns(8)
            .striped(true)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                for h in [
                    self.method.name(),
                    "Avg",
                    "Min",
                    "Max",
                    "Jitter",
                    "Loss",
                    "Added",
                    "MOS",
                ] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for p in Phase::ALL {
                    let Some(l) = self.latency(p) else { continue };
                    let ms = |v: f64| RichText::new(widgets::fmt_ms(v)).monospace();
                    ui.label(p.name());
                    ui.label(ms(l.avg).color(Level::of(l.avg, speed::VOIP_LATENCY_MS).color()));
                    ui.label(ms(l.min));
                    ui.label(ms(l.max));
                    ui.label(
                        ms(l.jitter).color(Level::of(l.jitter, speed::VOIP_JITTER_MS).color()),
                    );
                    ui.label(
                        RichText::new(format!("{:.1}% ({}/{})", l.loss_pct(), l.lost, l.sent))
                            .monospace()
                            .color(Level::of(l.loss_pct(), speed::VOIP_LOSS_PCT).color()),
                    );
                    match idle.filter(|_| p != Phase::Idle) {
                        Some(i) => ui.label(
                            RichText::new(format!(
                                "+{}",
                                widgets::fmt_ms((l.avg - i.avg).max(0.0))
                            ))
                            .monospace(),
                        ),
                        None => ui.label(""),
                    };
                    let m = l.mos();
                    ui.label(
                        RichText::new(format!("{m:.2} {}", speed::mos_label(m)))
                            .color(Level::of_mos(m).color()),
                    );
                    ui.end_row();
                }
            });
    }

    /// What the numbers mean, worst first.
    fn findings(&self) -> Vec<(Level, String)> {
        let mut out = Vec::new();
        let Some(idle) = self.latency(Phase::Idle) else {
            return out;
        };
        if let Some((p, l, added)) = self.worst_loaded() {
            let g = speed::bloat_grade(added);
            let level = Level::of_grade(g);
            if level != Level::Ok {
                out.push((
                    level,
                    format!(
                        "Bufferbloat {g}: latency rises {} while {}. Calls break up whenever \
someone fills the line; fix with smart queue management (SQM: fq_codel or CAKE) or bandwidth \
management on the firewall, shaped just below the line rate.",
                        widgets::fmt_ms(added),
                        p.ing()
                    ),
                ));
            }
            let mos = l.mos();
            out.push((
                Level::of_mos(mos),
                format!(
                    "VoIP: MOS {:.2} ({}) at idle, {mos:.2} ({}) while {}.",
                    idle.mos(),
                    speed::mos_label(idle.mos()),
                    speed::mos_label(mos),
                    p.ing()
                ),
            ));
        } else {
            out.push((
                Level::of_mos(idle.mos()),
                format!(
                    "VoIP: MOS {:.2} ({}) at idle.",
                    idle.mos(),
                    speed::mos_label(idle.mos())
                ),
            ));
        }
        for p in Phase::ALL {
            let Some(l) = self.latency(p) else { continue };
            let over: Vec<String> = [
                (
                    "latency",
                    l.avg,
                    speed::VOIP_LATENCY_MS,
                    widgets::fmt_ms(l.avg),
                ),
                (
                    "jitter",
                    l.jitter,
                    speed::VOIP_JITTER_MS,
                    widgets::fmt_ms(l.jitter),
                ),
                (
                    "loss",
                    l.loss_pct(),
                    speed::VOIP_LOSS_PCT,
                    format!("{:.1}%", l.loss_pct()),
                ),
            ]
            .into_iter()
            .filter(|(_, v, target, _)| v > target)
            .map(|(what, _, _, shown)| format!("{what} {shown}"))
            .collect();
            if !over.is_empty() {
                out.push((
                    Level::Bad,
                    format!(
                        "Over the VoIP targets while {}: {}.",
                        p.ing(),
                        over.join(", ")
                    ),
                ));
            }
        }
        if self.method == Method::Tcp {
            out.push((
                Level::Warn,
                "ICMP got no replies, so latency was measured with TCP connects to port 443; \
loss is less reliable that way."
                    .into(),
            ));
        }
        out.sort_by_key(|(l, _)| std::cmp::Reverse(*l as u8));
        out
    }

    fn has_results(&self) -> bool {
        self.probes.iter().any(|p| !p.is_empty()) || self.results.iter().any(Option::is_some)
    }

    /// Start time and logged text of a run that has just ended, once.
    pub fn take_finished(&mut self) -> Option<(String, String, Option<Table>)> {
        if self.job.is_some() {
            return None;
        }
        let started = self.run_started.take()?;
        let out = self.output();
        let table = out.as_ref().map(|_| self.table());
        Some((started, log::body(out, &self.err), table))
    }

    /// Start time of the run in progress.
    pub fn running_since(&self) -> Option<&str> {
        self.job.as_ref().and(self.run_started.as_deref())
    }

    /// Report text for the Results tab; None until something has run.
    pub fn output(&self) -> Option<String> {
        self.has_results().then(|| self.report())
    }

    fn report(&self) -> String {
        let mut head = vec![self.ran_host.clone()];
        head.extend(self.place());
        let mut s = format!("Speed test: {}\n", head.join(", "));
        let (secs, streams) = self.ran;
        for p in [Phase::Down, Phase::Up] {
            if let Some(t) = self.results[p.i()] {
                s += &format!(
                    "{:<10}{:>12}  ({}, {streams} streams, {secs} s)\n",
                    p.name(),
                    speed::fmt_rate(t.mbps),
                    speed::fmt_bytes(t.bytes)
                );
            }
        }
        let idle = self.latency(Phase::Idle);
        let mut rows = String::new();
        for p in Phase::ALL {
            let Some(l) = self.latency(p) else { continue };
            let added = match idle.filter(|_| p != Phase::Idle) {
                Some(i) => format!("+{}", widgets::fmt_ms((l.avg - i.avg).max(0.0))),
                None => String::new(),
            };
            rows += &format!(
                "{:<10}{:>10}{:>10}{:>10}{:>10}  {:<15}{:>10}  {:.2} {}\n",
                p.name(),
                widgets::fmt_ms(l.avg),
                widgets::fmt_ms(l.min),
                widgets::fmt_ms(l.max),
                widgets::fmt_ms(l.jitter),
                format!("{:.1}% ({}/{})", l.loss_pct(), l.lost, l.sent),
                added,
                l.mos(),
                speed::mos_label(l.mos())
            );
        }
        if !rows.is_empty() {
            s += &format!(
                "\n{:<10}{:>10}{:>10}{:>10}{:>10}  {:<15}{:>10}  MOS\n{rows}",
                self.method.name(),
                "Avg",
                "Min",
                "Max",
                "Jitter",
                "Loss",
                "Added"
            );
        }
        let findings = self.findings();
        if !findings.is_empty() {
            s += "\n";
            for (_, f) in findings {
                s += &format!("{f}\n");
            }
        }
        for w in &self.warns {
            s += &format!("warning: {w}\n");
        }
        s + "\n" + &targets_note()
    }

    fn table(&self) -> Table {
        let idle = self.latency(Phase::Idle);
        let rows = Phase::ALL
            .into_iter()
            .filter_map(|p| {
                let l = self.latency(p);
                let t = self.results[p.i()];
                if l.is_none() && t.is_none() {
                    return None;
                }
                let lat =
                    |f: fn(&Latency) -> f64| l.as_ref().map(|l| log::ms(f(l))).unwrap_or_default();
                let added = match (l, idle) {
                    (Some(l), Some(i)) if p != Phase::Idle => log::ms(l.avg - i.avg),
                    _ => String::new(),
                };
                Some(vec![
                    self.ran_host.clone(),
                    log::cell(self.ip),
                    p.name().to_lowercase(),
                    t.map(|t| format!("{:.2}", t.mbps)).unwrap_or_default(),
                    t.map(|t| format!("{:.1}", t.bytes as f64 / 1e6))
                        .unwrap_or_default(),
                    if p == Phase::Idle {
                        String::new()
                    } else {
                        self.ran.0.to_string()
                    },
                    if p == Phase::Idle {
                        String::new()
                    } else {
                        self.ran.1.to_string()
                    },
                    self.method.name().into(),
                    log::cell(l.map(|l| l.sent)),
                    log::cell(l.map(|l| l.lost)),
                    lat(|l| l.avg),
                    lat(|l| l.min),
                    lat(|l| l.max),
                    lat(|l| l.jitter),
                    l.map(|l| format!("{:.1}", l.loss_pct()))
                        .unwrap_or_default(),
                    added,
                    l.map(|l| format!("{:.2}", l.mos())).unwrap_or_default(),
                ])
            })
            .collect();
        Table {
            columns: COLUMNS,
            rows,
        }
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// Why the last run has no result, if it hasn't: its error, or a
    /// direction it ran that ended without one (a 429, a web filter).
    pub fn error(&self) -> Option<String> {
        if let Some(e) = &self.err {
            return Some(e.clone());
        }
        let down = self.down && self.pick != Pick::Upload;
        let up = self.up && self.pick != Pick::File;
        let missing = (down && self.results[Phase::Down.i()].is_none())
            || (up && self.results[Phase::Up.i()].is_none());
        missing.then(|| match self.warns.as_slice() {
            [] => "a direction ended without a result".to_string(),
            w => w.join(" "),
        })
    }

    /// Start a test with the current settings (also the full scan's).
    pub fn run(&mut self, ctx: &egui::Context) {
        let server = match self.pick {
            Pick::Cloudflare => Server::Cloudflare,
            Pick::File => Server::File(self.file_url.trim().to_string()),
            Pick::Upload => Server::Upload(self.upload_url.trim().to_string()),
        };
        let (secs, streams) = (self.secs, self.streams);
        let up = self.up && server.uploads();
        let down = self.down && server.downloads();
        let (pick, file_url, upload_url) =
            (self.pick, self.file_url.clone(), self.upload_url.clone());
        let (keep_down, keep_up) = (self.down, self.up);
        let host = server.host();
        *self = Self {
            pick,
            file_url,
            upload_url,
            secs,
            streams,
            down: keep_down,
            up: keep_up,
            ran: (secs, streams),
            ran_host: host.clone().unwrap_or_default(),
            ..Default::default()
        };
        if let Err(e) = host {
            self.err = Some(format!("Server: {e}"));
            return;
        }
        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            run(&tx, &server, secs, streams, down, up)
        }));
    }
}

/// Probes spaced `PROBE_EVERY` apart, start to start.
struct Prober {
    ip: IpAddr,
    method: Method,
    next: Instant,
}

impl Prober {
    /// Round-trip time, or None for no reply.
    fn probe(&mut self, tx: &Tx<Ev>, timeout_ms: u32) -> Option<f64> {
        tx.sleep(self.next.saturating_duration_since(Instant::now()));
        self.next = Instant::now() + PROBE_EVERY;
        match self.method {
            Method::Icmp => {
                let r = icmp::echo(self.ip, 128, timeout_ms, 32);
                r.is_reply().then_some(r.rtt_ms)
            }
            Method::Tcp => {
                let (state, ms) = net::tcp_probe(
                    SocketAddr::new(self.ip, 443),
                    Duration::from_millis(timeout_ms as u64),
                );
                matches!(state, TcpState::Open | TcpState::Closed).then_some(ms)
            }
        }
    }
}

/// Servers ▾: public servers by region; picking one fills in `url`. The
/// one in use is highlighted, and hovering the button names it.
fn servers(ui: &mut Ui, list: &[speed::Preset], url: &mut String) {
    let current = list.iter().find(|p| url.trim() == p.url);
    let tip = match current {
        Some(p) => format!(
            "Public servers to test against, by region\n\nNow: {} · {}",
            p.place, p.who
        ),
        None => "Public servers to test against, by region".to_string(),
    };
    // As tall as the window allows, scrolling past that.
    let max_h = ui.ctx().content_rect().height() - 80.0;
    widgets::tall_popups(ui, |ui| {
        widgets::named_menu(ui, "Servers", |ui| {
            egui::ScrollArea::vertical()
                .max_height(max_h)
                .show(ui, |ui| {
                    ui.set_width(260.0);
                    let mut region = "";
                    for p in list {
                        if p.region != region {
                            if !region.is_empty() {
                                ui.separator();
                            }
                            ui.label(RichText::new(p.region).small().strong());
                            region = p.region;
                        }
                        let on = url.trim() == p.url;
                        if ui
                            .selectable_label(on, format!("{} · {}", p.place, p.who))
                            .on_hover_text(p.url)
                            .clicked()
                        {
                            *url = p.url.into();
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Free public servers, best effort. If one fails or is slow, try \
                             another nearby.",
                            )
                            .weak(),
                        )
                        .wrap(),
                    );
                });
        })
        .response
        .on_hover_text(tip);
    });
}

fn run(tx: &Tx<Ev>, server: &Server, secs: u32, streams: usize, down: bool, up: bool) {
    let host = server.probe_host().unwrap_or_default();
    let ip = match net::resolve(&host, false) {
        Ok(ip) => ip,
        Err(e) => return tx.send(Ev::Error(format!("could not resolve {host}: {e}"))),
    };
    tx.send(Ev::Resolved(ip));
    // Which of IPv4 and IPv6 reach the server, worked out during the idle
    // phase, so the transfers don't stall on a broken one.
    let family = server.host().ok().map(|host| {
        let port = server.port();
        std::thread::spawn(move || speed::pick_family(&host, port))
    });
    // Only Cloudflare says where the test ran.
    let mut meta = (*server == Server::Cloudflare).then(|| {
        let agent = speed::agent(1);
        std::thread::spawn(move || speed::meta(&agent, speed::BASE))
    });

    let mut p = Prober {
        ip,
        method: Method::Icmp,
        next: Instant::now(),
    };
    tx.send(Ev::Phase(Phase::Idle));
    let (mut sent, mut replies) = (0, 0);
    while sent < IDLE_PROBES && !tx.cancelled() {
        let rtt = p.probe(tx, IDLE_TIMEOUT_MS);
        sent += 1;
        replies += rtt.is_some() as usize;
        tx.send(Ev::Probe(Phase::Idle, rtt));
        if p.method == Method::Icmp && replies == 0 && sent == ICMP_TRIES {
            p.method = Method::Tcp;
            sent = 0;
            tx.send(Ev::Method(Method::Tcp));
        }
    }
    send_meta(tx, &mut meta, false);
    let (family, note) = family
        .and_then(|t| t.join().ok())
        .unwrap_or((speed::Family::Any, None));
    if let Some(n) = note {
        tx.send(Ev::Note(n));
    }
    let agent = speed::agent_for(streams, family);

    for (on, phase, dir) in [(down, Phase::Down, Dir::Down), (up, Phase::Up, Dir::Up)] {
        if on && !tx.cancelled() {
            transfer(
                tx,
                &agent,
                &server.url(dir),
                &mut p,
                phase,
                dir,
                secs,
                streams,
            );
            send_meta(tx, &mut meta, false);
        }
    }
    send_meta(tx, &mut meta, !tx.cancelled());
}

/// Pass on where the test ran once the lookup is back; with `wait`, wait for it.
fn send_meta(tx: &Tx<Ev>, slot: &mut Option<JoinHandle<Option<Meta>>>, wait: bool) {
    if let Some(h) = slot.take_if(|h| wait || h.is_finished())
        && let Ok(Some(m)) = h.join()
    {
        tx.send(Ev::Meta(m));
    }
}

/// One direction for `secs`, probing latency the whole time.
#[allow(clippy::too_many_arguments)]
fn transfer(
    tx: &Tx<Ev>,
    agent: &ureq::Agent,
    url: &str,
    p: &mut Prober,
    phase: Phase,
    dir: Dir,
    secs: u32,
    streams: usize,
) {
    tx.send(Ev::Phase(phase));
    let t = Transfer::start(agent, url, dir, streams);
    let secs = secs as f64;
    let warm = speed::warmup(secs);
    let start = Instant::now();
    // (time, bytes) over the last second: 100 ms windows are too jumpy to read.
    let mut recent = std::collections::VecDeque::from([(start, 0)]);
    let mut warmed = None;
    while !tx.cancelled() && start.elapsed().as_secs_f64() < secs {
        let rtt = p.probe(tx, LOADED_TIMEOUT_MS);
        tx.send(Ev::Probe(phase, rtt));
        let (now, bytes) = (Instant::now(), t.bytes());
        if warmed.is_none() && (now - start).as_secs_f64() >= warm {
            warmed = Some((now, bytes));
        }
        while recent.len() > 1 && now - recent[1].0 >= Duration::from_secs(1) {
            recent.pop_front();
        }
        let (at, base) = recent[0];
        if warmed.is_some() {
            tx.send(Ev::Rate(
                phase,
                speed::mbps(bytes - base, (now - at).as_secs_f64()),
            ));
        }
        recent.push_back((now, bytes));
    }
    let (end, total) = (Instant::now(), t.bytes());
    let err = t.error();
    // An upload's bytes count as they leave: refused every time, they
    // aren't a speed.
    let refused = t.only_refused();
    t.stop(Duration::from_secs(2));
    if total == 0 || refused {
        let why = match err {
            // The error already says why: no guessing at web filters.
            Some(e) if e.contains("bot check") || e.contains("web page") => {
                format!("{} failed: {e}.", phase.name())
            }
            Some(e) => format!("{} failed: {e}. {BLOCKED_HINT}", phase.name()),
            None => format!("{} stopped before any data arrived.", phase.name()),
        };
        tx.send(Ev::Failed(phase, why));
        return;
    }
    // Slow start and filling buffers are left out; a run stopped before
    // the warm-up ended has no result.
    if let Some((from, base)) = warmed {
        let window = (end - from).as_secs_f64();
        if window >= 1.0 {
            tx.send(Ev::Done(
                phase,
                Throughput {
                    mbps: speed::mbps(total - base, window),
                    bytes: total,
                },
            ));
        }
    }
    // Let the queues drain before the next phase's probes.
    tx.sleep(Duration::from_millis(500));
}

fn targets_note() -> String {
    format!(
        "VoIP targets: latency < {:.0} ms, jitter < {:.0} ms, loss < {:.0}%. MOS is estimated \
with the simplified E-model (G.711): 4.34+ excellent, 4.03 good, 3.6 fair, 3.1 poor.",
        speed::VOIP_LATENCY_MS,
        speed::VOIP_JITTER_MS,
        speed::VOIP_LOSS_PCT
    )
}

/// A labelled figure with a smaller line under it.
fn tile(ui: &mut Ui, label: &str, value: String, sub: String, level: Option<Level>) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(112.0);
        ui.vertical(|ui| {
            ui.weak(label);
            let mut v = RichText::new(value).heading().strong();
            if let Some(l) = level {
                v = v.color(l.color());
            }
            ui.label(v);
            ui.weak(if sub.is_empty() { " ".into() } else { sub });
        });
    });
}

/// Live throughput, download then upload along one time line.
fn rate_chart(ui: &mut Ui, rates: &[Vec<f64>; 3], height: f32) {
    // A steady rate runs near the peak: room above it for the labels.
    const HEADROOM: f64 = 1.35;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let vis = ui.visuals();
    p.rect_filled(rect, crate::theme::R_CONTROL, vis.extreme_bg_color);
    let series = [
        (Phase::Down, widgets::ok()),
        (Phase::Up, crate::theme::accent()),
    ];
    let n: usize = series.iter().map(|(ph, _)| rates[ph.i()].len()).sum();
    if n == 0 {
        return;
    }
    let peak = series
        .iter()
        .flat_map(|(ph, _)| rates[ph.i()].iter())
        .fold(0.1f64, |a, &b| a.max(b))
        * HEADROOM;
    let max = crate::theme::glide(
        ui.ctx(),
        ui.id().with("rate_scale"),
        peak as f32,
        crate::theme::SLOW,
    ) as f64;
    let step = (rect.width() - 8.0) / (n.max(2) - 1) as f32;
    let y = |v: f64| rect.bottom() - 4.0 - (rect.height() - 8.0) * (v / max).min(1.0) as f32;
    let mut i = 0;
    let mut legend = rect.right() - 6.0;
    for (ph, colour) in series.iter().rev() {
        if !rates[ph.i()].is_empty() {
            let r = p.text(
                egui::pos2(legend, rect.top() + 4.0),
                egui::Align2::RIGHT_TOP,
                ph.name(),
                egui::FontId::proportional(crate::theme::SMALL),
                *colour,
            );
            legend = r.left() - 10.0;
        }
    }
    for (ph, colour) in series {
        let pts: Vec<egui::Pos2> = rates[ph.i()]
            .iter()
            .map(|&v| {
                let pt = egui::pos2(rect.left() + 4.0 + step * i as f32, y(v));
                i += 1;
                pt
            })
            .collect();
        if pts.len() > 1 {
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, colour)));
        }
    }
    p.text(
        rect.left_top() + egui::vec2(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        speed::fmt_rate(max / HEADROOM),
        egui::FontId::monospace(crate::theme::SMALL),
        vis.weak_text_color(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SpeedTool {
        let mut t = SpeedTool {
            ip: Some(IpAddr::from([192, 0, 2, 1])),
            ..Default::default()
        };
        t.probes[Phase::Idle.i()] = vec![Some(10.0), Some(12.0), Some(11.0), Some(13.0)];
        t.probes[Phase::Up.i()] = vec![Some(200.0), Some(260.0), None, Some(230.0)];
        t.results[Phase::Down.i()] = Some(Throughput {
            mbps: 412.3,
            bytes: 515_000_000,
        });
        t.results[Phase::Up.i()] = Some(Throughput {
            mbps: 38.2,
            bytes: 47_800_000,
        });
        t
    }

    #[test]
    fn a_bad_file_url_says_so_and_nothing_runs() {
        let ctx = egui::Context::default();
        let mut t = SpeedTool {
            pick: Pick::File,
            file_url: "ftp://files.example.net/1GB.bin".into(),
            ..Default::default()
        };
        t.run(&ctx);
        assert!(t.job.is_none() && t.run_started.is_none());
        assert!(t.err.as_deref().unwrap().contains("https://"));
        // The settings survive the reset.
        assert!(t.pick == Pick::File && t.up);
        assert_eq!(t.file_url, "ftp://files.example.net/1GB.bin");
    }

    #[test]
    fn rows_match_columns() {
        let t = sample().table();
        assert_eq!(t.rows.len(), 3);
        for r in &t.rows {
            assert_eq!(r.len(), t.columns.len());
        }
        // Download has a rate but no latency probes in this sample.
        assert_eq!(t.rows[1][2], "download");
        assert_eq!(t.rows[1][3], "412.30");
        assert_eq!(t.rows[1][10], "");
        assert_eq!(t.rows[2][15], "218.50");
    }

    #[test]
    fn report_explains_bufferbloat_and_voip() {
        let r = sample().report();
        assert!(r.contains("Download      412 Mbps"), "{r}");
        assert!(
            r.contains("Bufferbloat D: latency rises 218 ms while uploading"),
            "{r}"
        );
        assert!(
            r.contains("Over the VoIP targets while uploading: latency 230 ms, jitter"),
            "{r}"
        );
        // Worst first.
        let f = sample().findings();
        assert!(f.windows(2).all(|w| w[0].0 as u8 >= w[1].0 as u8));
        assert_eq!(f[0].0, Level::Bad);
    }

    #[test]
    fn worst_loaded_picks_the_most_added_latency() {
        let mut t = sample();
        t.probes[Phase::Down.i()] = vec![Some(40.0); 3];
        let (p, _, added) = t.worst_loaded().unwrap();
        assert_eq!(p, Phase::Up);
        assert_eq!(added, 218.5);
    }

    #[test]
    fn levels() {
        assert!(Level::of(0.0, 1.0) == Level::Ok);
        assert!(Level::of(1.5, 1.0) == Level::Warn);
        assert!(Level::of(31.0, 15.0) == Level::Bad);
        assert!(Level::of_grade("A+") == Level::Ok);
        assert!(Level::of_grade("F") == Level::Bad);
    }
}
