use crate::input::Field;
use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net::{self, dnsq};
use crate::widgets::{self, Action};
use eframe::egui::{self, RichText, Ui};
use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

/// Results (CSV export, the saved log): one row per result, these columns.
pub const COLUMNS: &[&str] = &["lookup", "source", "type", "value"];

/// Where a lookup is sent.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// The OS resolver (hosts file, DNS suffixes) for addresses; the
    /// configured DNS server for every other record type.
    System,
    Public(&'static str, &'static str),
    /// The zone's own nameserver: what the domain publishes, before caching.
    Authoritative,
    /// A DNS server typed in the box beside Resolver (a DC, the firewall),
    /// as `nslookup name server` asks it.
    Server,
    /// Every source side by side, to spot split DNS or stale caches.
    Compare,
}

const SOURCES: &[Source] = &[
    Source::System,
    Source::Public("Cloudflare", "1.1.1.1"),
    Source::Public("Google", "8.8.8.8"),
    Source::Public("Quad9", "9.9.9.9"),
    Source::Authoritative,
    Source::Server,
    Source::Compare,
];

impl Source {
    fn label(self) -> String {
        match self {
            Source::System => "System".into(),
            Source::Public(n, ip) => format!("{n} {ip}"),
            Source::Authoritative => "Authoritative".into(),
            Source::Server => "Server".into(),
            Source::Compare => "Compare all".into(),
        }
    }
}

/// Ends the error for a name that doesn't exist, so Compare can count it.
const NXDOMAIN: &str = "does not exist (NXDOMAIN)";

/// One source's answer: (type, value) rows, or why it failed.
type Rows = Result<Vec<(String, String)>, String>;

/// "A + AAAA" first (the default), then "All", then single record types.
const ADDRS: &str = "A + AAAA";
/// Every type in turn: ANY queries are deprecated (RFC 8482) and big
/// resolvers answer them with next to nothing.
const ALL: &str = "All";

enum Ev {
    /// (source, type, value)
    Record(String, String, String),
    Note(String),
    Done(f64),
    Error(String),
}

pub struct DnsTool {
    whois: super::whois::Whois,
    registration: bool,
    query: String,
    rtype: &'static str,
    source: Source,
    /// The DNS server for Source::Server, as typed.
    server: String,
    job: Option<Job<Ev>>,
    run_started: Option<String>,
    /// Query, type and source of the last run, for the report header.
    ran: String,
    /// The same for the status row: the name, then "TYPE via resolver".
    ran_shown: Option<(String, String)>,
    records: Vec<(String, String, String)>,
    notes: Vec<String>,
    took: Option<f64>,
    err: Option<String>,
}

impl Default for DnsTool {
    fn default() -> Self {
        Self {
            whois: Default::default(),
            registration: false,
            query: String::new(),
            rtype: ADDRS,
            source: Source::System,
            server: String::new(),
            job: None,
            run_started: None,
            ran: String::new(),
            ran_shown: None,
            records: Vec::new(),
            notes: Vec::new(),
            took: None,
            err: None,
        }
    }
}

impl DnsTool {
    /// Drain worker messages. Called every frame so results stay current
    /// while another tab is shown.
    pub fn poll(&mut self) -> bool {
        pump(&mut self.job, |ev| match ev {
            Ev::Record(s, k, v) => self.records.push((s, k, v)),
            Ev::Note(n) => self.notes.push(n),
            Ev::Done(ms) => self.took = Some(ms),
            Ev::Error(e) => self.err = Some(e),
        })
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::segmented(ui, |ui| {
                ui.selectable_value(&mut self.registration, false, "DNS records");
                ui.selectable_value(&mut self.registration, true, "WHOIS registration");
            });
        });
        ui.separator();
        if self.registration {
            self.whois.ui(ui, &mut self.query);
            return;
        }
        let running = self.poll();

        let mut enter = false;
        ui.horizontal_wrapped(|ui| {
            enter |= widgets::field(
                ui,
                "Name or IP",
                Field::Name,
                &mut self.query,
                widgets::MAIN_W,
                "example.com or 8.8.8.8",
            );
            match widgets::run_button(ui, running, enter) {
                Action::Start => self.start(ui.ctx()),
                Action::Stop => self.job.as_ref().map_or((), Job::stop),
                Action::None => {}
            }
            ui.separator();
            ui.label("Type");
            egui::ComboBox::from_id_salt("dns-type")
                .selected_text(self.rtype)
                .width(80.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.rtype, ADDRS, ADDRS);
                    ui.selectable_value(&mut self.rtype, ALL, ALL);
                    for (name, _) in dnsq::TYPES {
                        ui.selectable_value(&mut self.rtype, *name, *name);
                    }
                });
            ui.label("Resolver");
            egui::ComboBox::from_id_salt("dns-source")
                .selected_text(self.source.label())
                .show_ui(ui, |ui| {
                    for s in SOURCES {
                        ui.selectable_value(&mut self.source, *s, s.label());
                    }
                });
            // The server box shows for Server, and for Compare, which
            // adds the server when one is typed.
            if matches!(self.source, Source::Server | Source::Compare) {
                let hint = if self.source == Source::Server {
                    "192.0.2.53 or dc01"
                } else {
                    "and a server (optional)"
                };
                let r = widgets::line(ui, Field::Resolver, &mut self.server, 150.0, hint)
                    .on_hover_text(
                        "A DNS server's address, with :port if it isn't 53, or its name \
                         (looked up through this computer's own DNS)",
                    );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !running {
                    self.start(ui.ctx());
                }
            }
        });
        widgets::toolbar_note(
            ui,
            match self.source {
                Source::System => "System: as apps see it (hosts file, suffixes).",
                Source::Authoritative => {
                    "Authoritative: asks the zone's own nameserver, so you see what is published before any caching."
                }
                Source::Compare => {
                    "Compare: asks every resolver and the authoritative server, and flags answers that differ (split DNS, stale cache)."
                }
                Source::Public(..) => "Asks this public resolver directly: what the internet sees.",
                Source::Server => {
                    "Server: asks the DNS server you type, directly (a domain controller, the firewall, the ISP's), as nslookup does."
                }
            },
        );
        widgets::error(ui, &self.err);
        for n in &self.notes {
            widgets::warning(ui, n);
        }
        ui.separator();

        widgets::status_row(
            ui,
            |ui| {
                // What ran, then how many came back; after an error, the
                // error above says it.
                if let Some((name, what)) = &self.ran_shown {
                    ui.label(RichText::new(name).strong());
                    ui.separator();
                    ui.label(what);
                    if let (Some(ms), None) = (self.took, &self.err) {
                        ui.separator();
                        ui.label(format!(
                            "{} in {}",
                            widgets::plural(self.records.len(), "record", "records"),
                            widgets::fmt_ms(ms)
                        ));
                    }
                }
            },
            |ui| {
                ui.add_enabled_ui(!self.records.is_empty(), |ui| {
                    widgets::save_button(ui, "dns", || self.report());
                    widgets::copy_button(ui, || self.report());
                });
            },
        );
        if self.records.is_empty() && !running {
            // After a run the error or the record count above says what happened.
            if self.took.is_none() && self.err.is_none() {
                widgets::empty_state(
                    ui,
                    "Look up a name or address",
                    "Enter a name or IP and press Enter. Pick a record type, and a resolver to see what it answers.",
                    &[],
                );
            }
            return;
        }
        let show_source = self.records.iter().any(|r| r.0 != self.records[0].0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Grid::new("dns")
                    .striped(true)
                    .min_col_width(60.0)
                    .show(ui, |ui| {
                        for (s, k, v) in &self.records {
                            if show_source {
                                ui.weak(s);
                            }
                            ui.label(RichText::new(k).strong());
                            ui.add(egui::Label::new(RichText::new(v).monospace()).selectable(true));
                            ui.end_row();
                        }
                    });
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
        (!self.records.is_empty()).then(|| self.report())
    }

    fn report(&self) -> String {
        let mut s = format!("DNS lookup of {}\n", self.ran);
        for n in &self.notes {
            s += &format!("! {n}\n");
        }
        let w = self.records.iter().map(|r| r.0.len()).max().unwrap_or(0);
        for (src, k, v) in &self.records {
            s += &format!("{src:<w$}  {k:<6} {v}\n");
        }
        s
    }

    /// Records, then Compare's notes as rows of type "note".
    fn table(&self) -> Option<Table> {
        let q = self.ran.clone();
        let rows = self
            .records
            .iter()
            .map(|(src, k, v)| vec![q.clone(), src.clone(), k.clone(), v.clone()])
            .chain(
                self.notes
                    .iter()
                    .map(|n| vec![q.clone(), String::new(), "note".into(), n.clone()]),
            )
            .collect();
        Some(Table {
            columns: COLUMNS,
            rows,
        })
    }

    /// Start a run with the given target (used by the full scan).
    pub fn run(&mut self, ctx: &egui::Context, query: &str) {
        self.query = query.into();
        self.rtype = ADDRS;
        self.source = Source::System;
        self.start(ctx);
    }

    /// Start a run against one DNS server (the scene tour).
    pub fn run_server(&mut self, ctx: &egui::Context, query: &str, server: &str) {
        self.query = query.into();
        self.rtype = ADDRS;
        self.source = Source::Server;
        self.server = server.into();
        self.start(ctx);
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// Why the last run stopped short, if it did.
    pub fn error(&self) -> Option<&str> {
        self.err.as_deref()
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.err = None;
        self.took = None;
        self.records.clear();
        self.notes.clear();
        self.ran_shown = None;
        let q = match crate::input::dns_name(&self.query) {
            Ok(q) => q,
            Err(e) => return self.err = Some(e),
        };
        // An IP is always a reverse (PTR) lookup.
        let types: Vec<u16> = if q.parse::<IpAddr>().is_ok() {
            vec![dnsq::PTR]
        } else if self.rtype == ADDRS {
            vec![dnsq::A, dnsq::AAAA]
        } else if self.rtype == ALL {
            // PTR only makes sense for an IP, handled above.
            dnsq::TYPES
                .iter()
                .map(|t| t.1)
                .filter(|&t| t != dnsq::PTR)
                .collect()
        } else {
            dnsq::TYPES
                .iter()
                .filter(|t| t.0 == self.rtype)
                .map(|t| t.1)
                .collect()
        };
        let source = self.source;
        let server = match (source, self.server.trim()) {
            (Source::Server, "") => {
                return self.err =
                    Some("type a DNS server's address or name in the box beside Resolver".into());
            }
            (Source::Server | Source::Compare, s) if !s.is_empty() => match server_spec(s) {
                Ok(spec) => Some(spec),
                Err(e) => return self.err = Some(e),
            },
            _ => None,
        };
        let what: Vec<String> = types.iter().map(|&t| dnsq::type_name(t)).collect();
        let what = what.join("/");
        let shown = if types == [dnsq::PTR] {
            "PTR"
        } else {
            self.rtype
        };
        let via = match (&server, source) {
            (Some(s), Source::Server) => format!("Server {}", s.shown()),
            (Some(s), _) => format!("{} and {}", source.label(), s.shown()),
            _ => source.label(),
        };
        self.ran = format!("{q} ({shown}) via {via}");
        self.ran_shown = Some((q.clone(), format!("{shown} via {via}")));
        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            let t0 = Instant::now();
            let sources: Vec<Source> = if source == Source::Compare {
                SOURCES[..SOURCES.len() - 1]
                    .iter()
                    .copied()
                    .filter(|&s| s != Source::Server || server.is_some())
                    .collect()
            } else {
                vec![source]
            };
            let results: Vec<(String, Rows)> = std::thread::scope(|s| {
                let hs: Vec<_> = sources
                    .iter()
                    .map(|&src| {
                        let (q, types, server) = (&q, &types, &server);
                        s.spawn(move || lookup(src, q, types, server.as_ref()))
                    })
                    .collect();
                hs.into_iter().filter_map(|h| h.join().ok()).collect()
            });
            let compare = sources.len() > 1;
            let mut sets = Vec::new();
            for (label, r) in &results {
                match r {
                    // One error slot: in Compare each empty source gets a note.
                    Ok(rows) if rows.is_empty() && compare => {
                        tx.send(Ev::Note(format!("{label}: no records")))
                    }
                    Ok(rows) if rows.is_empty() => tx.send(Ev::Error(no_records(&q, &what))),
                    Ok(rows) => {
                        for (k, v) in rows {
                            tx.send(Ev::Record(label.clone(), k.clone(), v.clone()));
                        }
                    }
                    Err(e) if compare => {
                        tx.send(Ev::Record(label.clone(), "error".into(), e.clone()))
                    }
                    Err(e) => tx.send(Ev::Error(e.clone())),
                }
                if let Some(set) = comparable(r, &types) {
                    sets.push((label, set));
                }
            }
            if compare && local_only(&q) {
                tx.send(Ev::Note(format!(
                    "{q} is a private address: only this network's DNS can name it, and the \
                     internet's resolvers always say it doesn't exist, so the answers aren't \
                     compared"
                )));
            } else if compare {
                for n in differences(&sets) {
                    tx.send(Ev::Note(n));
                }
            }
            tx.send(Ev::Done(t0.elapsed().as_secs_f64() * 1000.0));
        }));
    }
}

/// What a source's answer counts as in Compare, or None to leave it out.
/// "Doesn't exist" is an answer (a name known only inside is the classic
/// split-DNS case); timeouts and SERVFAIL are not, and an authoritative
/// server answering an alias with just the CNAME (target in another zone)
/// isn't a difference either.
fn comparable(r: &Rows, types: &[u16]) -> Option<BTreeSet<String>> {
    // DS lives in the parent zone: the authoritative server never has it.
    let types: Vec<u16> = types.iter().copied().filter(|&t| t != dnsq::DS).collect();
    let types = types.as_slice();
    match r {
        Ok(rows) => {
            let set = answer_set(rows, types);
            let alias_only = set.is_empty() && rows.iter().any(|(k, _)| k == "CNAME");
            (!alias_only).then_some(set)
        }
        Err(e) if e.ends_with(NXDOMAIN) => Some(BTreeSet::new()),
        Err(_) => None,
    }
}

/// The records of the requested types (not CNAMEs met on the way), so
/// sources that do and don't chase an alias compare equal.
fn answer_set(rows: &[(String, String)], types: &[u16]) -> BTreeSet<String> {
    let names: Vec<String> = types.iter().map(|&t| dnsq::type_name(t)).collect();
    rows.iter()
        .filter(|(k, _)| names.contains(k))
        .map(|(k, v)| format!("{k} {v}"))
        .collect()
}

/// An address whose reverse name only this network can know: private,
/// shared (CGNAT), loopback, link-local or IPv6 unique-local. The
/// internet's resolvers answer NXDOMAIN for every one (RFC 6303), so
/// comparing them with this network's DNS always "differs".
fn local_only(q: &str) -> bool {
    match q.trim().parse::<IpAddr>() {
        Ok(IpAddr::V4(v)) => {
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || (v.octets()[0] == 100 && v.octets()[1] & 0xC0 == 64)
        }
        Ok(IpAddr::V6(v)) => {
            let first = v.segments()[0];
            v.is_loopback()
                || v.is_unspecified()
                || first & 0xFE00 == 0xFC00
                || first & 0xFFC0 == 0xFE80
        }
        Err(_) => false,
    }
}

/// One note per source whose answer differs from the first source's.
fn differences(sets: &[(&String, BTreeSet<String>)]) -> Vec<String> {
    let Some((base_label, base)) = sets.first() else {
        return Vec::new();
    };
    sets[1..]
        .iter()
        .filter(|(_, s)| s != base)
        .map(|(label, _)| {
            format!(
                "{label} answers differently from {base_label} (normal for CDN / geo-DNS names; for your own records it means split DNS or a stale cache)"
            )
        })
        .collect()
}

/// The DNS server typed for Source::Server.
#[derive(Clone, Debug, PartialEq)]
enum ServerSpec {
    Addr(SocketAddr),
    /// A name, looked up through this computer's own DNS when the run starts.
    Name(String, u16),
}

impl ServerSpec {
    /// As the status row and report name it: the port only when it isn't 53.
    fn shown(&self) -> String {
        match self {
            ServerSpec::Addr(a) if a.port() == 53 => a.ip().to_string(),
            ServerSpec::Addr(a) => a.to_string(),
            ServerSpec::Name(n, 53) => n.clone(),
            ServerSpec::Name(n, p) => format!("{n}:{p}"),
        }
    }
}

/// What's typed in the server box: an address (`192.0.2.53`,
/// `192.0.2.53:5353`, `[2001:db8::53]:53`) or a name, with an optional port.
fn server_spec(s: &str) -> Result<ServerSpec, String> {
    let s = s.trim();
    let bad = |why: String| format!("the DNS server should be an address or a name: {why}");
    let t = crate::input::host(s).map_err(bad)?;
    let port = t.port.unwrap_or(53);
    if port == 0 {
        return Err(bad("port 0 isn't a port".into()));
    }
    if let Ok(ip) = t.host.parse::<IpAddr>() {
        return Ok(ServerSpec::Addr(SocketAddr::new(ip, port)));
    }
    // All digits and dots is a mistyped address, not a name.
    if t.host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(bad(format!("'{}' isn't an IP address", t.host)));
    }
    Ok(ServerSpec::Name(t.host, port))
}

/// The server's address and its label, looking a name up first (IPv4
/// first, as a DNS server is usually reached by it).
fn server_addr(spec: &ServerSpec) -> Result<(String, SocketAddr), (String, String)> {
    match spec {
        ServerSpec::Addr(a) => Ok((format!("Server {}", spec.shown()), *a)),
        ServerSpec::Name(n, port) => {
            let label = format!("Server {}", spec.shown());
            match net::lookup_all(n).ok().and_then(|v| v.first().copied()) {
                Some(ip) => Ok((format!("{label} ({ip})"), SocketAddr::new(ip, *port))),
                None => Err((
                    label,
                    format!(
                        "couldn't find the DNS server {n}: this computer's DNS has no address for it"
                    ),
                )),
            }
        }
    }
}

/// Query one source. Returns its display label and (type, value) rows.
fn lookup(src: Source, q: &str, types: &[u16], server: Option<&ServerSpec>) -> (String, Rows) {
    match src {
        // The OS resolver answers addresses and reverse lookups of an IP; a
        // PTR query for a name (x.in-addr.arpa) goes to the DNS server.
        Source::System
            if types == [dnsq::A, dnsq::AAAA]
                || (types == [dnsq::PTR] && q.parse::<IpAddr>().is_ok()) =>
        {
            ("System".into(), system_lookup(q))
        }
        Source::System => match dnsq::system_servers().first() {
            Some(&ip) => {
                let label = format!("System {ip}");
                (
                    label,
                    direct(dnsq::Client::new(SocketAddr::new(ip, 53)), q, types),
                )
            }
            None => ("System".into(), Err("no system DNS server found".into())),
        },
        Source::Public(_, ip) => {
            let addr = SocketAddr::new(ip.parse().expect("valid resolver IP"), 53);
            (src.label(), direct(dnsq::Client::new(addr), q, types))
        }
        Source::Authoritative => match authoritative(q) {
            Ok((ns, c)) => (format!("Auth {ns}"), direct(c, q, types)),
            Err(e) => ("Authoritative".into(), Err(e)),
        },
        Source::Server => match server.map(server_addr) {
            Some(Ok((label, addr))) => (label, direct(dnsq::Client::new(addr), q, types)),
            Some(Err((label, e))) => (label, Err(e)),
            None => ("Server".into(), Err("no DNS server typed".into())),
        },
        Source::Compare => unreachable!("Compare is expanded into its sources"),
    }
}

/// Addresses through the OS resolver, plus where each one points back to.
fn system_lookup(q: &str) -> Rows {
    if let Ok(ip) = q.parse::<IpAddr>() {
        return Ok(net::reverse(ip)
            .map(|n| vec![("PTR".into(), n)])
            .unwrap_or_default());
    }
    // The OS resolver can't tell "no such name" from "no DNS server
    // answered", so don't claim the domain is at fault.
    let ips = net::lookup_all(q).map_err(|e| {
        let mut m = format!(
            "the system resolver couldn't resolve {q} ({e}); pick a public resolver to tell a \
missing record from a local DNS problem"
        );
        if q.starts_with('_') {
            m += "; names like _service._tcp hold SRV records, set Type to SRV";
        }
        m
    })?;
    let mut rows: Vec<(String, String)> = ips
        .iter()
        .map(|ip| {
            let kind = if ip.is_ipv4() { "A" } else { "AAAA" };
            (kind.to_string(), ip.to_string())
        })
        .collect();
    // Reverse each address: shows where a name really lands.
    for ip in ips {
        if let Some(n) = net::reverse(ip) {
            rows.push(("PTR".into(), format!("{ip} ➡ {n}")));
        }
    }
    Ok(rows)
}

/// "No records" message, steering `_service._proto` names toward SRV.
fn no_records(q: &str, what: &str) -> String {
    let mut s = format!("{q} has no {what} records");
    if q.starts_with('_') && what != "SRV" {
        s += "; names like _service._tcp hold SRV records, set Type to SRV";
    }
    s
}

/// Raw query of each type, in parallel; answers include any CNAME chain
/// on the way. A type that fails is skipped unless nothing answered.
fn direct(c: dnsq::Client, q: &str, types: &[u16]) -> Rows {
    let name = match q.parse::<IpAddr>() {
        Ok(ip) => dnsq::reverse_name(ip),
        Err(_) => q.to_string(),
    };
    let answers: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = types
            .iter()
            .map(|&t| {
                let (c, name) = (&c, &name);
                s.spawn(move || c.ask(name, t))
            })
            .collect();
        hs.into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err(std::io::Error::other("lookup failed")))
            })
            .collect()
    });
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut err = None;
    for a in answers {
        let m = match a {
            Ok(m) => m,
            Err(e) => {
                err.get_or_insert(e.to_string());
                continue;
            }
        };
        if m.rcode == dnsq::NXDOMAIN {
            return Err(format!("{name} {NXDOMAIN}"));
        }
        for rr in m.answers {
            // Signatures on every type of a signed zone are noise in All;
            // DNSKEY and DS already show the zone is signed.
            if rr.rtype == dnsq::RRSIG && types.len() > 2 {
                continue;
            }
            let row = (dnsq::type_name(rr.rtype), rr.data.to_string());
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
    }
    match err {
        Some(e) if rows.is_empty() => Err(e),
        _ => Ok(rows),
    }
}

/// A client for the first reachable nameserver of the zone holding `q`.
/// The zone is found through this computer's own DNS server, as a name
/// typed here would be looked up anyway: an internal name (an AD zone, a
/// client's host) isn't sent to a public resolver, and finds its own
/// internal servers.
fn authoritative(q: &str) -> Result<(String, dnsq::Client), String> {
    let server = dnsq::system_servers()
        .first()
        .copied()
        .ok_or("no system DNS server found to find the zone through")?;
    let c = dnsq::Client::new(SocketAddr::new(server, 53));
    let name = match q.parse::<IpAddr>() {
        Ok(ip) => dnsq::reverse_name(ip),
        Err(_) => q.to_string(),
    };
    let zone = net::domain::zone_of(&c, &name).map_err(|e| e.to_string())?;
    if no_zone(&zone) {
        // Only the root's SOA came back: no zone holds the name, and a
        // root server's NXDOMAIN isn't the domain's own answer.
        return Err(format!(
            "no DNS zone holds {name}: there's no authoritative server to ask"
        ));
    }
    let ns = c
        .ask(&zone, dnsq::NS)
        .map_err(|e| e.to_string())?
        .names(dnsq::NS);
    for host in &ns {
        let ips = c.ask(host, dnsq::A).map(|m| m.ips()).unwrap_or_default();
        if let Some(&ip) = ips.first() {
            let direct = dnsq::Client::direct(ip);
            // Skip a nameserver that is down rather than failing the lookup.
            if direct.ask(&zone, dnsq::SOA).is_ok() {
                return Ok((host.clone(), direct));
            }
        }
    }
    Err(format!("no reachable nameserver for {zone}"))
}

/// The zone found is the root (or nothing): the name is in no zone.
fn no_zone(zone: &str) -> bool {
    zone.trim_end_matches('.').is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_server_box() {
        let addr = |s: &str| ServerSpec::Addr(s.parse().unwrap());
        assert_eq!(server_spec("192.0.2.53"), Ok(addr("192.0.2.53:53")));
        assert_eq!(
            server_spec(" 192.0.2.53:5353 "),
            Ok(addr("192.0.2.53:5353"))
        );
        assert_eq!(server_spec("2001:db8::53"), Ok(addr("[2001:db8::53]:53")));
        assert_eq!(
            server_spec("[2001:db8::53]:54"),
            Ok(addr("[2001:db8::53]:54"))
        );
        assert_eq!(server_spec("dc01"), Ok(ServerSpec::Name("dc01".into(), 53)));
        assert_eq!(
            server_spec("dc01.corp.example.com:5353"),
            Ok(ServerSpec::Name("dc01.corp.example.com".into(), 5353))
        );
        for bad in ["dc01:x", "dc01:0", "192.0.2.300", "dc 01", "a::b::c"] {
            assert!(server_spec(bad).is_err(), "{bad}");
        }
        assert_eq!(server_spec("192.0.2.53").unwrap().shown(), "192.0.2.53");
        assert_eq!(server_spec("dc01:5353").unwrap().shown(), "dc01:5353");
    }

    #[test]
    fn the_root_is_no_zone() {
        assert!(no_zone("") && no_zone(".") && !no_zone("example.com"));
    }

    #[test]
    fn hints_srv_for_service_names() {
        assert_eq!(
            no_records("example.com", "MX"),
            "example.com has no MX records"
        );
        assert!(no_records("_imaps._tcp.gmail.com", "A/AAAA").ends_with("set Type to SRV"));
        assert!(!no_records("_imaps._tcp.gmail.com", "SRV").contains("set Type"));
    }

    #[test]
    fn ds_left_out_of_compare() {
        // Resolvers return the parent's DS; the zone's own server can't.
        let row = |k: &str, v: &str| (k.to_string(), v.to_string());
        let types = [dnsq::NS, dnsq::DS];
        let resolver: Rows = Ok(vec![
            row("NS", "ns1.x"),
            row("DS", "tag 1  alg 13  digest 2"),
        ]);
        let auth: Rows = Ok(vec![row("NS", "ns1.x")]);
        assert_eq!(comparable(&resolver, &types), comparable(&auth, &types));
    }

    #[test]
    fn nxdomain_counts_in_compare() {
        let types = [dnsq::A, dnsq::AAAA];
        let nx: Rows = Err(format!("localhost {NXDOMAIN}"));
        let timeout: Rows = Err("no answer from 1.1.1.1".into());
        let alias: Rows = Ok(vec![("CNAME".into(), "x.cdn.test".into())]);
        assert_eq!(comparable(&nx, &types), Some(BTreeSet::new()));
        assert_eq!(comparable(&timeout, &types), None);
        assert_eq!(comparable(&alias, &types), None);
        let sys: Rows = Ok(vec![("A".into(), "127.0.0.1".into())]);
        let (ls, lc) = ("System".to_string(), "Cloudflare 1.1.1.1".to_string());
        let d = differences(&[
            (&ls, comparable(&sys, &types).unwrap()),
            (&lc, comparable(&nx, &types).unwrap()),
        ]);
        assert_eq!(d.len(), 1, "a name missing outside is flagged");
    }

    #[test]
    fn private_addresses_arent_compared_with_the_internet() {
        for q in [
            "10.0.0.1",
            "192.168.1.1",
            "172.16.5.4",
            "100.64.0.1",
            "169.254.1.1",
            "127.0.0.1",
            "fd00::1",
            "fe80::1",
            "::1",
        ] {
            assert!(local_only(q), "{q}");
        }
        for q in [
            "203.0.113.25",
            "1.1.1.1",
            "100.128.0.1",
            "2001:db8::1",
            "example.com",
        ] {
            assert!(!local_only(q), "{q}");
        }
    }

    #[test]
    fn compares_answer_sets() {
        let types = [dnsq::A, dnsq::AAAA];
        let row = |k: &str, v: &str| (k.to_string(), v.to_string());
        let a = answer_set(&[row("CNAME", "x.cdn"), row("A", "192.0.2.1")], &types);
        let b = answer_set(&[row("A", "192.0.2.1")], &types);
        let c = answer_set(&[row("A", "10.0.0.5")], &types);
        assert_eq!(a, b, "a CNAME on the way doesn't count as a difference");
        let (la, lb, lc) = (
            "System".to_string(),
            "Cloudflare".to_string(),
            "Auth".to_string(),
        );
        assert!(differences(&[(&la, a.clone()), (&lb, b)]).is_empty());
        let d = differences(&[(&la, a), (&lc, c)]);
        assert_eq!(d.len(), 1);
        assert!(d[0].starts_with("Auth answers differently from System"));
    }
}
