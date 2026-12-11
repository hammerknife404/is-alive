use crate::input::Field;
use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net::ports::{self, PRESETS, Proto, label, parse_spec, service_name};
use crate::net::tls::{self, Level};
use crate::net::udp::{self, UdpState};
use crate::net::{self, TcpState};
use crate::widgets::{self, Action};
use eframe::egui::{self, RichText, Ui};
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

/// Results (CSV export, the saved log): one row per result, these columns.
pub const COLUMNS: &[&str] = &[
    "host",
    "ip",
    "port",
    "state",
    "service",
    "rtt_ms",
    "error",
    "tls_status",
    "tls_issued_to",
    "tls_issued_by",
    "tls_expires",
    "detail",
];

/// What a port gave back, over its protocol.
#[derive(Clone, Debug, PartialEq)]
enum State {
    Tcp(TcpState),
    Udp(UdpState),
}

/// One port's result. `ms`: the connect or reply time.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    port: u16,
    proto: Proto,
    state: State,
    ms: f64,
}

impl Row {
    fn open(&self) -> bool {
        matches!(
            self.state,
            State::Tcp(TcpState::Open) | State::Udp(UdpState::Open(_))
        )
    }

    fn error(&self) -> Option<&str> {
        match &self.state {
            State::Tcp(TcpState::Error(e)) | State::Udp(UdpState::Error(e)) => Some(e),
            _ => None,
        }
    }

    /// A UDP port's answer, or what its silence or closing means; "" for
    /// TCP (its certificate has columns of its own).
    fn detail(&self) -> String {
        match &self.state {
            State::Udp(UdpState::Open(said)) => said.clone(),
            State::Udp(UdpState::Silent) => udp::silence(self.port).into(),
            State::Udp(UdpState::Closed) => {
                "Nothing listens here: the host said so (ICMP port unreachable)".into()
            }
            _ => String::new(),
        }
    }

    /// Listed with closed and filtered hidden: open ports, errors, and
    /// every result on a VPN's UDP port (its silence or closing is the
    /// answer to the question asked).
    fn shown(&self, show_closed: bool) -> bool {
        show_closed
            || match &self.state {
                State::Udp(_) if udp::Kind::of(self.port).is_vpn() => true,
                State::Tcp(TcpState::Closed | TcpState::Filtered)
                | State::Udp(UdpState::Closed | UdpState::Silent) => false,
                _ => true,
            }
    }
}

enum Ev {
    Resolved(IpAddr, usize),
    Result(Row),
    Cert(u16, Result<tls::Info, String>),
    Error(String),
}

/// How long a certificate read waits for the server.
const TLS_WAIT: Duration = Duration::from_secs(5);

pub struct PortTool {
    host: String,
    /// The host the last run checked, as typed then: what its report and
    /// table name.
    ran_host: String,
    ports: String,
    /// The ports the last run checked: the box's, or Common for a run
    /// started elsewhere (which leaves the box as the user typed it).
    ran_ports: String,
    timeout_ms: u32,
    threads: usize,
    rate: u32,
    show_closed: bool,
    prefer_v6: bool,
    /// Read the TLS certificate on open ports that speak TLS.
    certs: bool,
    job: Option<Job<Ev>>,
    run_started: Option<String>,
    started_at: Instant,
    target: Option<IpAddr>,
    total: usize,
    results: Vec<Row>,
    /// What each open TLS port presented, or why it couldn't be read.
    tls: BTreeMap<u16, Result<tls::Info, String>>,
    /// The port whose certificate window is open.
    cert_view: Option<u16>,
    err: Option<String>,
}

impl Default for PortTool {
    fn default() -> Self {
        Self {
            host: String::new(),
            ran_host: String::new(),
            ports: PRESETS[0].1.into(),
            ran_ports: String::new(),
            timeout_ms: 1500,
            threads: widgets::SPEEDS[widgets::DEFAULT_SPEED].1,
            rate: widgets::SPEEDS[widgets::DEFAULT_SPEED].2,
            show_closed: false,
            prefer_v6: false,
            certs: true,
            job: None,
            run_started: None,
            started_at: Instant::now(),
            target: None,
            total: 0,
            results: Vec::new(),
            tls: BTreeMap::new(),
            cert_view: None,
            err: None,
        }
    }
}

impl PortTool {
    /// For the screenshot tour: a made-up finished Firewall / VPN run on a
    /// documentation address, TCP and UDP rows. Nothing is sent.
    pub fn sample_for_shots(&mut self) {
        self.host = "vpn.example.com".into();
        self.ran_host = self.host.clone();
        self.ports = PRESETS
            .iter()
            .find(|(name, _)| name.contains("VPN"))
            .map_or(PRESETS[0].1, |p| p.1)
            .into();
        self.ran_ports = self.ports.clone();
        self.target = Some(IpAddr::from([203, 0, 113, 10]));
        let tcp = |port, state, ms| Row {
            port,
            proto: Proto::Tcp,
            state: State::Tcp(state),
            ms,
        };
        let udp = |port, state, ms| Row {
            port,
            proto: Proto::Udp,
            state: State::Udp(state),
            ms,
        };
        self.results = vec![
            tcp(22, TcpState::Filtered, 0.0),
            tcp(443, TcpState::Open, 18.2),
            udp(
                500,
                UdpState::Open(
                    "IKEv2 VPN answers: it wants DH group 19 (256-bit ECP), not the probe's 14"
                        .into(),
                ),
                21.7,
            ),
            tcp(1723, TcpState::Filtered, 0.0),
            udp(1194, UdpState::Closed, 0.0),
            tcp(4433, TcpState::Open, 19.0),
            udp(4500, UdpState::Silent, 0.0),
            tcp(8443, TcpState::Closed, 0.0),
            tcp(10443, TcpState::Filtered, 0.0),
            udp(51820, UdpState::Silent, 0.0),
        ];
        self.total = self.results.len();
    }

    /// Drain worker messages. Called every frame so results stay current
    /// while another tab is shown.
    pub fn poll(&mut self) -> bool {
        pump(&mut self.job, |ev| match ev {
            Ev::Resolved(ip, n) => (self.target, self.total) = (Some(ip), n),
            // Keep port order without re-sorting the whole list each frame.
            Ev::Result(row) => {
                let at = self
                    .results
                    .partition_point(|r| (r.port, r.proto) < (row.port, row.proto));
                self.results.insert(at, row);
            }
            Ev::Cert(p, r) => {
                self.tls.insert(p, r);
            }
            Ev::Error(e) => self.err = Some(e),
        })
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let running = self.poll();

        let mut enter = false;
        // Enter in Ports: the run button is drawn before the box.
        let mut ports_enter = false;
        // Ports and Presets ▾ on the Host row, after ▶ Start, where the
        // window has room for a useful box (one row, inside the height
        // budget); on a row of their own under Host where it hasn't.
        let mut one_row = false;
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
            one_row = ui.available_width() >= PORTS_ROW_MIN;
            if one_row {
                ui.separator();
                ports_enter = self.ports_box(ui);
            }
        });
        if !one_row {
            ui.horizontal(|ui| ports_enter = self.ports_box(ui));
        }
        if ports_enter && !running {
            self.start(ui.ctx());
        }
        let mut summary = vec![
            widgets::speed_name(self.threads, self.rate).to_string(),
            format!("timeout {} ms", self.timeout_ms),
        ];
        if self.show_closed {
            summary.push("closed shown".into());
        }
        // Said either way: a chip that only shows when on leaves "off"
        // to be noticed missing.
        summary.push(
            if self.certs {
                "certificates"
            } else {
                "no certificates"
            }
            .into(),
        );
        if self.prefer_v6 {
            summary.push("IPv6 first".into());
        }
        widgets::options(ui, "ports", &summary, |ui| {
            ui.horizontal_wrapped(|ui| {
                widgets::num(ui, "Timeout", &mut self.timeout_ms, 100..=30_000, " ms");
                widgets::speed(ui, "port_speed", &mut self.threads, &mut self.rate);
                crate::widgets::tick(
                    ui,
                    true,
                    egui::Checkbox::new(&mut self.show_closed, "Show closed/filtered"),
                );
                crate::widgets::tick(
                    ui,
                    true,
                    egui::Checkbox::new(&mut self.prefer_v6, "Prefer IPv6"),
                );
                crate::widgets::tick(
                    ui,
                    true,
                    egui::Checkbox::new(&mut self.certs, "Certificates"),
                )
                .on_hover_text(
                    "Read the TLS certificate on each open port that speaks TLS (HTTPS, SSL-VPN, \
                     LDAPS...): who it's for, who issued it, when it expires, and whether this \
                     computer trusts it",
                );
            });
        });
        widgets::error(ui, &self.err);
        ui.separator();

        let open = self.results.iter().filter(|r| r.open()).count();
        let first_err = self.results.iter().find_map(Row::error);
        widgets::status_row(
            ui,
            |ui| {
                if let Some(ip) = self.target {
                    ui.label(RichText::new(ip.to_string()).strong());
                    ui.separator();
                }
                if self.total > 0 {
                    let c = if open > 0 {
                        widgets::ok()
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.label(RichText::new(format!("{open} open")).color(c).strong());
                    ui.label(format!("· {} / {} checked", self.results.len(), self.total));
                    // A run started elsewhere checks Common and leaves the
                    // box as typed: say so rather than let the box mislead.
                    if self.ran_ports.trim() != self.ports.trim() {
                        let name = PRESETS
                            .iter()
                            .find(|(_, spec)| *spec == self.ran_ports.trim())
                            .map_or_else(|| widgets::short(&self.ran_ports, 24), |p| p.0.into());
                        ui.weak(format!("· {name} ports")).on_hover_text(format!(
                            "These results are for {}, not the ports in the box",
                            self.ran_ports
                        ));
                    }
                }
            },
            |ui| {
                ui.add_enabled_ui(!self.results.is_empty(), |ui| {
                    widgets::save_button(ui, "ports", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );
        if let Some(e) = first_err {
            // Errors (no route, bad address, out of sockets) are always shown:
            // hiding them would make a broken scan look like "0 open".
            widgets::error_text(ui, &format!("Some probes failed: {e}"));
        }
        if running && self.total > 0 {
            widgets::progress(ui, self.results.len(), self.total, self.started_at);
        }
        if self.results.is_empty() {
            if !running {
                widgets::empty_state(
                    ui,
                    "Check a host's ports",
                    "Enter a host and press Enter. Ports takes lists and ranges (U:500 for a UDP \
                     port), or pick a preset: Firewall / VPN checks the SSL-VPN portals and \
                     whether IKE, OpenVPN and WireGuard answer.",
                    &[],
                );
            }
            return;
        }

        self.cert_window(ui.ctx());
        // Virtualized: a full 1-65535 scan with closed ports shown stays fast.
        let rows: Vec<&Row> = self
            .results
            .iter()
            .filter(|r| r.shown(self.show_closed))
            .collect();
        if rows.is_empty() && !running {
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                ui.weak("No open ports. Closed and filtered ones are hidden.");
                if ui
                    .button("Show closed/filtered")
                    .on_hover_text("List every port checked (also in Options)")
                    .clicked()
                {
                    self.show_closed = true;
                }
            });
            return;
        }
        let any_udp = rows.iter().any(|r| r.proto == Proto::Udp);
        let any_tls = !self.tls.is_empty();
        ui.horizontal(|ui| {
            for ((h, w), right) in ["Port", "State", "Service", "Time"]
                .iter()
                .zip(COLS)
                .zip(RIGHT)
            {
                cell(ui, w, 18.0, right, RichText::new(*h).strong());
            }
            ui.add_space(COL_GAP);
            if any_udp {
                ui.label(RichText::new("Details").strong());
            } else if any_tls {
                ui.label(RichText::new("Certificate").strong());
            }
        });
        let now = chrono::Utc::now();
        let mut view = None;
        // As tall as a click target: the certificate cell opens its details.
        let row_h = crate::theme::TARGET_H + ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            row_h,
            rows.len(),
            |ui, range| {
                for (i, row) in range.clone().zip(&rows[range]) {
                    let (txt, c) = state_label(&row.state);
                    let time = if row.open() {
                        widgets::fmt_ms(row.ms)
                    } else {
                        String::new()
                    };
                    if i % 2 == 1 {
                        // Painted first so it sits behind the row: matches the striped grids.
                        let top = ui.cursor().top();
                        let rect = egui::Rect::from_x_y_ranges(
                            ui.max_rect().x_range(),
                            top..=top + crate::theme::TARGET_H,
                        );
                        ui.painter()
                            .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
                    }
                    ui.horizontal(|ui| {
                        let h = crate::theme::TARGET_H;
                        let texts = [
                            RichText::new(label(row.port, row.proto)).monospace(),
                            RichText::new(txt).color(c),
                            RichText::new(service_name(row.port)),
                            RichText::new(time),
                        ];
                        for ((t, w), right) in texts.into_iter().zip(COLS).zip(RIGHT) {
                            cell(ui, w, h, right, t);
                        }
                        ui.add_space(COL_GAP);
                        match row.proto {
                            Proto::Tcp => {
                                if let Some(r) = self.tls.get(&row.port) {
                                    view = view.or(cert_cell(ui, r, now).then_some(row.port));
                                }
                            }
                            Proto::Udp => udp_cell(ui, row),
                        }
                    });
                }
            },
        );
        if view.is_some() {
            self.cert_view = view;
        }
    }

    /// Ports and Presets ▾, filling the rest of their row; true on Enter.
    fn ports_box(&mut self, ui: &mut Ui) -> bool {
        // What Presets ▾ takes, so the box ends where the menu starts.
        let menu_w = 96.0;
        let at_start = (ui.cursor().min.x - ui.max_rect().min.x).abs() < 0.5;
        let label_w = if at_start { widgets::LEAD_W } else { 48.0 };
        let enter = widgets::field(
            ui,
            "Ports",
            Field::Ports,
            &mut self.ports,
            (ui.available_width() - label_w - menu_w).max(120.0),
            "22,80,443,8000-8100, U:500 for UDP",
        );
        widgets::named_menu(ui, "Presets", |ui| {
            for (name, spec) in PRESETS {
                if ui.button(*name).on_hover_text(*spec).clicked() {
                    self.ports = spec.to_string();
                    ui.close();
                }
            }
        });
        enter
    }

    /// The certificate window, for the port picked in the table.
    fn cert_window(&mut self, ctx: &egui::Context) {
        let Some(port) = self.cert_view else { return };
        let Some(Ok(info)) = self.tls.get(&port) else {
            self.cert_view = None;
            return;
        };
        let now = chrono::Utc::now();
        let (level, _) = info.verdict(now);
        let rows = info.details(now);
        let mut open = true;
        // Over the middle of the window, clear of the row clicked.
        widgets::window(
            ctx,
            "ports_cert",
            format!("Certificate · {}:{port}", info.name),
            &mut open,
            |w| w.default_width(480.0),
            |ui| {
                egui::Grid::new("ports_cert_grid")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        for (i, (k, v)) in rows.iter().enumerate() {
                            ui.weak(*k);
                            let t = RichText::new(v);
                            let t = if i == 0 {
                                t.color(level_colour(level)).strong()
                            } else {
                                t
                            };
                            ui.add(egui::Label::new(t).wrap().selectable(true));
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                if ui.button("Copy").clicked() {
                    widgets::copy(ui.ctx(), cert_text(info, port, now));
                    widgets::toast("Certificate details copied", true);
                }
            },
        );
        if !open {
            self.cert_view = None;
        }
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
        (!self.results.is_empty()).then(|| self.report())
    }

    fn report(&self) -> String {
        let host = self.target.map(|i| i.to_string()).unwrap_or_default();
        let mut s = format!("Port scan of {} ({host})\n", self.ran_host);
        let now = chrono::Utc::now();
        let w = if self.results.iter().any(|r| r.proto == Proto::Udp) {
            9
        } else {
            5
        };
        for row in &self.results {
            if row.shown(self.show_closed) {
                s += &format!(
                    "{:>w$}  {:<9} {}\n",
                    label(row.port, row.proto),
                    state_label(&row.state).0,
                    service_name(row.port)
                );
                let detail = row.detail();
                if !detail.is_empty() {
                    s += &format!("         {detail}\n");
                }
                if row.proto == Proto::Udp {
                    continue;
                }
                match self.tls.get(&row.port) {
                    Some(Ok(info)) => {
                        for (k, v) in info.details(now) {
                            s += &format!("         {k}: {v}\n");
                        }
                    }
                    Some(Err(e)) => s += &format!("         Certificate: not read ({e})\n"),
                    None => {}
                }
            }
        }
        s
    }

    /// Every result, closed and filtered included: filter in the spreadsheet.
    fn table(&self) -> Option<Table> {
        let ip = log::cell(self.target);
        let now = chrono::Utc::now();
        let rows = self
            .results
            .iter()
            .map(|row| {
                let tls = match row.proto {
                    Proto::Tcp => self.tls.get(&row.port),
                    Proto::Udp => None,
                };
                vec![
                    self.ran_host.clone(),
                    ip.clone(),
                    label(row.port, row.proto),
                    state_label(&row.state).0.to_string(),
                    service_name(row.port).to_string(),
                    if row.open() {
                        log::ms(row.ms)
                    } else {
                        String::new()
                    },
                    row.error().unwrap_or("").to_string(),
                ]
                .into_iter()
                .chain(tls_cells(tls, now))
                .chain([row.detail()])
                .collect()
            })
            .collect();
        Some(Table {
            columns: COLUMNS,
            rows,
        })
    }

    /// Check `host`'s Common ports, started from elsewhere (Full scan, a
    /// Sweep or Map card, Results). The Ports box keeps what the user
    /// typed; the status row says the run checked Common.
    pub fn run(&mut self, ctx: &egui::Context, host: &str) {
        self.host = host.into();
        self.start_with(ctx, PRESETS[0].1.into());
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// Why the last run stopped short, if it did.
    pub fn error(&self) -> Option<&str> {
        self.err.as_deref()
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.start_with(ctx, self.ports.clone());
    }

    /// Check the ports `spec` names on the Host box's host.
    fn start_with(&mut self, ctx: &egui::Context, mut spec: String) {
        // What won't read leaves the last run's results as they were.
        let host = match crate::input::host(&self.host) {
            Ok(t) => {
                // A port typed with the host (nas:5001, a link) is the one checked.
                if let Some(p) = t.port {
                    self.ports = p.to_string();
                    spec = self.ports.clone();
                }
                t.host
            }
            Err(e) => return self.err = Some(e),
        };
        let ports = match parse_spec(&spec) {
            Ok(p) => p,
            Err(e) => return self.err = Some(e),
        };
        self.err = None;
        self.target = None;
        self.results.clear();
        self.tls.clear();
        self.cert_view = None;
        self.total = 0;
        self.ran_host = self.host.trim().to_string();
        self.ran_ports = spec;
        let timeout = Duration::from_millis(self.timeout_ms as u64);
        let (threads, rate, v6, certs) = (self.threads, self.rate, self.prefer_v6, self.certs);

        self.run_started = Some(log::now());
        self.started_at = Instant::now();
        self.job = Some(Job::spawn(ctx, move |tx| {
            let ip = match net::resolve(&host, v6) {
                Ok(ip) => ip,
                Err(e) => return tx.send(Ev::Error(format!("could not resolve {host}: {e}"))),
            };
            tx.send(Ev::Resolved(ip, ports.len()));
            // The name as typed is what the certificate must be valid for.
            let name = host.trim_matches(['[', ']']).to_string();
            net::par_for(&ports, threads, rate, tx.cancel_flag(), |&(p, proto)| {
                let addr = SocketAddr::new(ip, p);
                if proto == Proto::Udp {
                    let (state, ms) = udp::probe(addr, timeout);
                    return tx.send(Ev::Result(Row {
                        port: p,
                        proto,
                        state: State::Udp(state),
                        ms,
                    }));
                }
                let (state, ms) = net::tcp_check(addr, timeout);
                let open = state == TcpState::Open;
                tx.send(Ev::Result(Row {
                    port: p,
                    proto,
                    state: State::Tcp(state),
                    ms,
                }));
                let want = ports::tls(p);
                if !certs || !open || want == ports::Tls::No {
                    return;
                }
                match tls::probe(&name, addr, TLS_WAIT) {
                    Ok(info) => tx.send(Ev::Cert(p, Ok(info))),
                    // An unknown port that isn't TLS: nothing to say.
                    Err(_) if want == ports::Tls::Maybe => {}
                    Err(e) => tx.send(Ev::Cert(p, Err(e.to_string()))),
                }
            });
        }));
    }
}

/// The room left on the Host row, after ▶ Start, that Ports and Presets ▾
/// need to sit on it: the label, a box worth typing in, the menu.
const PORTS_ROW_MIN: f32 = 380.0;

/// The table's fixed columns (Port, State, Service, Time), which of them
/// are numbers (right-aligned, the rest left), and the gap before the
/// Details or Certificate column.
const COLS: [f32; 4] = [84.0, 80.0, 120.0, 72.0];
const RIGHT: [bool; 4] = [true, false, false, true];
const COL_GAP: f32 = 12.0;

/// One cell of the table, `w` wide: text left-aligned, a number right.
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

fn level_colour(l: Level) -> egui::Color32 {
    match l {
        Level::Good => widgets::ok(),
        Level::Warn => widgets::warn(),
        Level::Bad => widgets::bad(),
    }
}

/// A port's Certificate cell: the verdict and whom it's for; or why it
/// couldn't be read. True when it was clicked.
fn cert_cell(
    ui: &mut Ui,
    r: &Result<tls::Info, String>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    match r {
        Ok(info) => {
            let (level, line) = info.summary(now);
            let icon = match level {
                Level::Good => "🔒",
                Level::Warn => "⚠",
                Level::Bad => "✖",
            };
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{icon} {line}")).color(level_colour(level)),
                )
                .truncate()
                .sense(egui::Sense::click()),
            )
            .on_hover_text("Click for the certificate's details")
            .clicked()
        }
        Err(e) => {
            ui.add(egui::Label::new(RichText::new("No TLS reply").weak()).truncate())
                .on_hover_text(e);
            false
        }
    }
}

/// The certificate window's text, for Copy.
fn cert_text(info: &tls::Info, port: u16, now: chrono::DateTime<chrono::Utc>) -> String {
    let mut s = format!("Certificate of {}:{port}\n", info.name);
    for (k, v) in info.details(now) {
        s += &format!("{k}: {v}\n");
    }
    s
}

/// The CSV's certificate columns for one port.
fn tls_cells(
    r: Option<&Result<tls::Info, String>>,
    now: chrono::DateTime<chrono::Utc>,
) -> [String; 4] {
    match r {
        Some(Ok(info)) => {
            let leaf = info.leaf();
            [
                info.verdict(now).1.join("; "),
                leaf.map_or(String::new(), |c| c.subject.clone()),
                leaf.map_or(String::new(), |c| c.issuer.clone()),
                leaf.and_then(|c| c.not_after)
                    .map_or(String::new(), |t| t.format("%Y-%m-%d").to_string()),
            ]
        }
        Some(Err(e)) => [
            format!("not read: {e}"),
            String::new(),
            String::new(),
            String::new(),
        ],
        None => Default::default(),
    }
}

fn state_label(s: &State) -> (&'static str, egui::Color32) {
    match s {
        State::Tcp(TcpState::Open) | State::Udp(UdpState::Open(_)) => ("open", widgets::ok()),
        State::Tcp(TcpState::Closed) | State::Udp(UdpState::Closed) => ("closed", widgets::bad()),
        State::Tcp(TcpState::Filtered) => ("filtered", widgets::warn()),
        State::Udp(UdpState::Silent) => ("no answer", widgets::warn()),
        State::Tcp(TcpState::Error(_)) | State::Udp(UdpState::Error(_)) => {
            ("error", widgets::bad())
        }
    }
}

/// A UDP port's Details cell: what it answered, or what its silence or
/// closing means. Cut to fit; the whole line on hover.
fn udp_cell(ui: &mut Ui, row: &Row) {
    let detail = row.detail();
    let text = RichText::new(&detail);
    let text = if row.open() { text } else { text.weak() };
    ui.add(egui::Label::new(text).truncate())
        .on_hover_text(detail);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that won't read leaves the last results; the report names
    /// the host that ran, not what the box says now.
    #[test]
    fn a_bad_host_keeps_the_last_run() {
        let mut t = PortTool {
            ran_host: "nas.local".into(),
            results: vec![Row {
                port: 22,
                proto: Proto::Tcp,
                state: State::Tcp(TcpState::Open),
                ms: 1.0,
            }],
            ..Default::default()
        };
        t.host = "not a host!".into();
        t.start(&egui::Context::default());
        assert!(t.err.is_some() && t.job.is_none());
        assert_eq!(t.results.len(), 1);
        assert!(t.report().starts_with("Port scan of nas.local"));
        assert_eq!(t.table().unwrap().rows[0][0], "nas.local");
    }

    /// A run started elsewhere checks Common and leaves the box as typed;
    /// what ran is kept to say so. The tab's own run checks the box.
    #[test]
    fn a_run_from_elsewhere_keeps_the_ports_typed() {
        let ctx = egui::Context::default();
        let mut t = PortTool {
            ports: "8006".into(),
            ..Default::default()
        };
        t.run(&ctx, "127.0.0.1");
        assert_eq!(t.ports, "8006");
        assert_eq!(t.ran_ports, PRESETS[0].1);
        t.job = None;
        t.start(&ctx);
        assert_eq!(t.ran_ports, "8006");
        t.job = None;
    }
}
