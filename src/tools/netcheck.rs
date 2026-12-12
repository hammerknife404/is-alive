//! Network checks, run by Full scan: whether a captive portal answers in
//! the internet's place, whether HTTPS is inspected on the way out,
//! whether more than one adapter has a default gateway (wired and Wi-Fi to
//! different ones: a way round the firewall), whether a VPN is up and the
//! internet goes through it (then the rest measures the VPN, not the site),
//! whether this computer's clock is right and so are the domain
//! controllers' (where DNS lists some), whether the site's public names
//! resolve differently inside (split DNS), the path MTU to the internet,
//! and a Wi-Fi snapshot with the access points nearby when the way out is
//! Wi-Fi. No tab of its own: the run is logged to Results like the others.
//!
//! And Scan Wi-Fi, from a Network checks run in Results: an active scan,
//! logged as a Wi-Fi scan run of its own. Never part of Full scan: it makes
//! the radio hop channels, which would disturb the probes running then.

use crate::job::{Job, pump};
use crate::log::{self, Table};
use crate::net::checks::{self, Item, Portal, Status};
use crate::net::hostinfo::HostInfo;
use crate::net::{dctime, dnsq, netconf, pmtu, splitdns, wifi};
use eframe::egui;
use std::net::IpAddr;
use std::time::Duration;

/// Results table columns.
pub const COLUMNS: &[&str] = &["check", "status", "detail"];

/// What Scan Wi-Fi logs under, and its table's columns: one row per
/// access point, strongest first; `connected` is "yes" on the one this
/// computer is on.
pub const SCAN: &str = "Wi-Fi scan";
pub const SCAN_COLUMNS: &[&str] = &[
    "ssid",
    "bssid",
    "band",
    "channel",
    "signal_dbm",
    "signal_pct",
    "connected",
];

/// A finished Wi-Fi scan: its text and table rows.
struct Scanned {
    text: String,
    rows: Vec<Vec<String>>,
}

/// How long each site or time server gets.
const WAIT: Duration = Duration::from_secs(4);
/// How long each domain controller or DNS query gets, per try (two
/// tries).
const DC_WAIT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct NetCheck {
    job: Option<Job<Item>>,
    run_started: Option<String>,
    items: Vec<Item>,
    scan: Option<Job<Scanned>>,
    scan_started: Option<String>,
    scanned: Option<Scanned>,
}

impl NetCheck {
    /// Start the checks; a run already going is replaced.
    pub fn run(&mut self, ctx: &egui::Context) {
        self.items.clear();
        self.run_started = Some(log::now());
        self.job = Some(Job::spawn(ctx, move |tx| {
            // The portal first-hand, alongside the sites: HTTPS is judged
            // knowing whether a portal answered.
            let (portal, seen) = std::thread::scope(|s| {
                let p = s.spawn(|| checks::portal(WAIT));
                let hs: Vec<_> = checks::SITES
                    .iter()
                    .map(|site| s.spawn(move || checks::present(site, WAIT)))
                    .collect();
                let seen: Vec<Result<checks::Seen, String>> = hs
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(|_| Err("check failed".into())))
                    .collect();
                let portal = p
                    .join()
                    .unwrap_or_else(|_| Portal::Unreached("check failed".into()));
                (portal, seen)
            });
            tx.send(checks::judge_portal(&portal));
            tx.send(checks::judge_https(&seen, &portal));
            // Two ways out (wired and Wi-Fi to different gateways): read
            // from the adapters, nothing sent.
            tx.send(checks::judge_gateways(&netconf::gateways()));
            // A VPN, and whether the internet goes through it: read too.
            let route = netconf::adapter_to(pmtu::TARGET);
            tx.send(checks::judge_vpn(route.as_ref(), &netconf::vpns()));
            if tx.cancelled() {
                return;
            }
            // The clock, the path MTU (a few seconds: retries) and the
            // Wi-Fi snapshot at once, reported in that order.
            std::thread::scope(|s| {
                let stop = || tx.cancelled();
                let mtu = s.spawn(move || pmtu::measure(pmtu::INTERNET, &stop, &mut |_, _| {}));
                // The list of access points the system already has: no scan.
                let air = route
                    .as_ref()
                    .filter(|a| a.wifi)
                    .map(|a| s.spawn(move || (wifi::snapshot(a), wifi::nearby(a, false))));
                // The domain's controllers, found through DNS and asked
                // their time alongside the public servers.
                let local = HostInfo::local();
                let (lan, logged_on) = (local.lan, local.domain.clone());
                let dns = s.spawn(move || {
                    let conf = lan.map(|(ip, _)| netconf::read(ip));
                    let suffix = conf.as_ref().and_then(|c| c.suffix.clone());
                    let ds = dctime::domains(logged_on.as_deref(), suffix.as_deref());
                    // The adapter's own DNS servers: a local stub (systemd-
                    // resolved's 127.0.0.53) hides whether an answer came
                    // from a zone of the server's own.
                    let mut inside: Vec<IpAddr> = conf
                        .map(|c| c.dns)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|ip| !ip.is_loopback())
                        .collect();
                    if inside.is_empty() {
                        inside = dnsq::system_servers();
                    }
                    std::thread::scope(|s| {
                        let split = s.spawn(|| splitdns::look(&ds, &inside, DC_WAIT));
                        let dcs = dctime::look(&ds, &dnsq::system_servers(), DC_WAIT);
                        (dcs, split.join().ok())
                    })
                });
                let off = checks::offset(WAIT);
                let source = crate::net::clock::synced_to();
                tx.send(checks::judge_clock(off.as_ref(), source.as_ref()));
                if let Ok((dcs, split)) = dns.join() {
                    if let Some(item) =
                        dctime::judge(&dcs, local.domain.as_deref(), off.as_ref(), local.gateway)
                    {
                        tx.send(item);
                    }
                    if let Some(item) = split.and_then(|o| splitdns::judge(&o, &dctime::ips(&dcs)))
                    {
                        tx.send(item);
                    }
                }
                let vpn = route.as_ref().filter(|a| a.vpn).map(|a| a.name.as_str());
                if let Ok((base, sizes)) = mtu.join() {
                    tx.send(pmtu::judge(pmtu::INTERNET, &base, &sizes, vpn));
                }
                if let (Some(h), Some(a)) = (air, &route)
                    && let Ok((w, near)) = h.join()
                {
                    tx.send(wifi::judge(&w, &a.name));
                    tx.send(wifi::judge_nearby(&near, linked(&w)));
                }
            });
        }));
    }

    /// Drain the worker's verdicts; true while it runs.
    pub fn poll(&mut self) -> bool {
        let scanning = pump(&mut self.scan, |s| self.scanned = Some(s));
        pump(&mut self.job, |item| self.items.push(item)) || scanning
    }

    /// Scan Wi-Fi: ask the adapter to scan, then list what it heard. A
    /// scan already going is replaced.
    pub fn scan_wifi(&mut self, ctx: &egui::Context) {
        self.scanned = None;
        self.scan_started = Some(log::now());
        self.scan = Some(Job::spawn(ctx, move |tx| {
            let route = netconf::adapter_to(pmtu::TARGET);
            let Some(a) = route.filter(|a| a.wifi) else {
                tx.send(Scanned {
                    text: "Not scanned: the way out isn't over Wi-Fi now.\n".into(),
                    rows: Vec::new(),
                });
                return;
            };
            let w = wifi::snapshot(&a);
            let near = wifi::nearby(&a, true);
            if tx.cancelled() {
                return;
            }
            let here = linked(&w);
            let mut text = self::text(&[wifi::judge_nearby(&near, here)]);
            let rows = match &near {
                wifi::Neighbours::Listed(n) => wifi::rows(n, here),
                _ => Vec::new(),
            };
            for r in &rows {
                let signal = match (r[4].as_str(), r[5].as_str()) {
                    ("", "") => String::new(),
                    ("", pct) => format!("{pct}%"),
                    (dbm, _) => format!("{dbm} dBm"),
                };
                let ssid = if r[0].is_empty() { "(hidden)" } else { &r[0] };
                let here = if r[6] == "yes" { "  ← connected" } else { "" };
                text += &format!(
                    "{ssid:<32} {}  {:>7} ch {:>3}  {signal:>8}{here}\n",
                    r[1], r[2], r[3]
                );
            }
            tx.send(Scanned { text, rows });
        }));
    }

    /// Start time of the Wi-Fi scan in progress.
    pub fn scan_running_since(&self) -> Option<&str> {
        self.scan.as_ref().and(self.scan_started.as_deref())
    }

    /// Start time, logged text and table of a Wi-Fi scan that has just
    /// ended, once.
    pub fn take_finished_scan(&mut self) -> Option<(String, String, Option<Table>)> {
        if self.scan.is_some() {
            return None;
        }
        let started = self.scan_started.take()?;
        let done = self.scanned.take();
        let (text, rows) = done.map_or((None, Vec::new()), |d| (Some(d.text), d.rows));
        Some((
            started,
            log::body(text, &None),
            Some(Table {
                columns: SCAN_COLUMNS,
                rows,
            }),
        ))
    }

    /// Start time of the run in progress.
    pub fn running_since(&self) -> Option<&str> {
        self.job.as_ref().and(self.run_started.as_deref())
    }

    /// The verdicts so far, one line each.
    pub fn output(&self) -> Option<String> {
        (!self.items.is_empty()).then(|| text(&self.items))
    }

    /// Start time, logged text and table of a run that has just ended, once.
    pub fn take_finished(&mut self) -> Option<(String, String, Option<Table>)> {
        if self.job.is_some() {
            return None;
        }
        let started = self.run_started.take()?;
        let rows = self
            .items
            .iter()
            .map(|i| {
                vec![
                    i.check.to_string(),
                    i.status.tag().to_string(),
                    i.detail.clone(),
                ]
            })
            .collect();
        Some((
            started,
            log::body(self.output(), &None),
            Some(Table {
                columns: COLUMNS,
                rows,
            }),
        ))
    }
}

/// Full scan's Port Check of the gateway: the address to check, or the run
/// logged in its place.
pub enum GatewayPorts {
    /// Check this address's ports (Port Check's Common preset).
    Check(String),
    /// Subnet Sweep's Mgmt ports is Off, the choice for a network that
    /// mustn't be port-scanned: nothing is sent, and this run says so in
    /// Results, where the Port Check would have been.
    Skipped(log::Entry),
}

/// A skipped Port Check's last line: Results' few words for it.
pub const PORTS_SKIPPED: &str = "Skipped: Mgmt ports is Off";

/// What Full scan does about the gateway's ports, with Subnet Sweep's Mgmt
/// ports `off` or not. Nothing without a gateway.
pub fn gateway_ports(gateway: Option<&str>, off: bool) -> Option<GatewayPorts> {
    let gw = gateway?;
    if !off {
        return Some(GatewayPorts::Check(gw.to_string()));
    }
    let now = log::now();
    Some(GatewayPorts::Skipped(log::Entry {
        tool: "Port Check",
        started: now.clone(),
        ended: now,
        // Short lines: the output reads like a run's, on a small window too.
        text: format!(
            "Full scan didn't check the gateway's ports ({gw}).\n\
             Mgmt ports is Off in Subnet Sweep's Options:\n\
             a network you mustn't port-scan.\n\
             To check them, set it to Smart or All hosts,\n\
             or use Port Check.\n\
             {PORTS_SKIPPED}\n"
        ),
        // No target: Run again can't port-scan it.
        table: None,
    }))
}

/// A domain whose PDC emulator runs on its own clock, 6 minutes slow, for
/// the scene tour: fictional names, documentation addresses.
fn dc_sample() -> Item {
    use crate::net::ntp::Reply;
    let at = |last: u8, stratum: u8, refid: [u8; 4], offset: f64| {
        Some(dctime::Probe {
            ip: std::net::Ipv4Addr::new(192, 0, 2, last),
            got: Ok(Reply {
                leap: 0,
                stratum,
                refid,
                offset: Some(offset),
            }),
        })
    };
    let found = dctime::Looked::Found(dctime::Found {
        domain: "corp.example.com".into(),
        listed: 2,
        dcs: vec![
            dctime::Dc {
                name: "dc01.corp.example.com".into(),
                pdc: true,
                at: at(10, 1, *b"LOCL", 360.0),
            },
            dctime::Dc {
                name: "dc02.corp.example.com".into(),
                pdc: false,
                at: at(11, 2, [192, 0, 2, 10], 359.5),
            },
        ],
        feeds: Vec::new(),
    });
    let me = checks::Offset {
        secs: 0.3,
        from: "against time.cloudflare.com".into(),
    };
    dctime::judge(&found, None, Some(&me), None).expect("a row")
}

/// An AD domain named after the public one, hiding www inside, for the
/// scene tour.
fn split_sample() -> Item {
    let seen = |addrs: &[[u8; 4]], aa: bool| {
        Ok(splitdns::Seen {
            addrs: addrs.iter().map(|&a| a.into()).collect(),
            aa,
        })
    };
    let pair = |name: &str, inside, outside| splitdns::Pair {
        name: name.into(),
        inside,
        outside,
    };
    let o = splitdns::Outcome::Looked(splitdns::Looked {
        zone: "example.com".into(),
        inside: "192.0.2.10".parse().expect("an address"),
        public: std::net::Ipv4Addr::new(1, 1, 1, 1),
        pairs: vec![
            pair(
                "example.com",
                seen(&[[192, 0, 2, 10], [192, 0, 2, 11]], true),
                seen(&[[203, 0, 113, 25]], false),
            ),
            pair(
                "www.example.com",
                seen(&[], true),
                seen(&[[203, 0, 113, 25]], false),
            ),
            pair(
                "mail.example.com",
                seen(&[[10, 0, 0, 20]], true),
                seen(&[[203, 0, 113, 30]], false),
            ),
            pair(
                "autodiscover.example.com",
                seen(&[[203, 0, 113, 30]], true),
                seen(&[[203, 0, 113, 30]], false),
            ),
        ],
    });
    let dcs = [
        std::net::Ipv4Addr::new(192, 0, 2, 10),
        std::net::Ipv4Addr::new(192, 0, 2, 11),
    ];
    splitdns::judge(&o, &dcs).expect("a row")
}

/// A made-up run on Wi-Fi for the scene tour, through the real verdicts:
/// fictional names, documentation MACs.
pub fn sample_for_shots() -> (String, String, Option<Table>) {
    let here = wifi::Snapshot {
        ssid: Some("Example Guest".into()),
        bssid: Some("02:00:5e:10:00:01".into()),
        freq_mhz: Some(5180),
        signal_dbm: Some(-58),
        width_mhz: Some(80),
        tx_mbps: Some(780.0),
        rx_mbps: Some(866.7),
        ..Default::default()
    };
    let ap = |ssid: &str, n: u8, freq: u32, dbm: i32| wifi::Bss {
        ssid: Some(ssid.into()),
        bssid: format!("02:00:5e:10:00:{n:02x}"),
        freq_mhz: Some(freq),
        channel: wifi::band_channel(freq).map(|(_, c)| c),
        signal_dbm: Some(dbm),
        signal_pct: None,
    };
    let near = wifi::Neighbours::Listed(wifi::Nearby {
        aps: vec![
            ap("Example Guest", 1, 5180, -58),
            ap("Example Staff", 2, 5180, -64),
            ap("Neighbour", 3, 5180, -77),
            ap("Example Staff", 4, 5745, -70),
        ],
        age_secs: Some(12),
        scanned: false,
    });
    let sizes = pmtu::search(
        pmtu::LOW,
        |s| {
            if s > 1492 {
                pmtu::Probe::TooBig {
                    mtu: Some(1492),
                    from: Some("192.0.2.1".parse().expect("an address")),
                }
            } else {
                pmtu::Probe::Through
            }
        },
        &|| false,
    );
    let mut t = NetCheck {
        run_started: Some(log::now()),
        items: vec![
            checks::judge_vpn(
                Some(&netconf::Adapter {
                    name: "Wi-Fi".into(),
                    ..Default::default()
                }),
                &[netconf::Vpn {
                    name: "wg0".into(),
                    desc: String::new(),
                    networks: vec![("10.20.0.0".parse().expect("an address"), 16)],
                }],
            ),
            dc_sample(),
            split_sample(),
            pmtu::judge(pmtu::INTERNET, &pmtu::Probe::Through, &sizes, None),
            wifi::judge(&wifi::Wifi::Connected(here.clone()), "Wi-Fi"),
            wifi::judge_nearby(&near, Some(&here)),
        ],
        ..Default::default()
    };
    t.take_finished().expect("a finished run")
}

/// The access point a snapshot says this computer is on, when it says.
fn linked(w: &wifi::Wifi) -> Option<&wifi::Snapshot> {
    match w {
        wifi::Wifi::Connected(s) | wifi::Wifi::Denied(s) => Some(s),
        _ => None,
    }
}

/// Whether a Network checks run looked at Wi-Fi: where Scan Wi-Fi is
/// offered.
pub fn on_wifi(rows: &[Vec<String>]) -> bool {
    rows.iter().any(|r| {
        r.first()
            .is_some_and(|c| c == "Wi-Fi" || c == "Nearby Wi-Fi")
    })
}

/// Results' few words for a Wi-Fi scan: "14 access points · 3 on channel
/// 36", the channel being the connected one's.
pub fn scan_summary(rows: &[Vec<String>]) -> String {
    let mut s = crate::widgets::plural(rows.len(), "access point", "access points");
    let mine = rows.iter().find(|r| r.get(6).is_some_and(|c| c == "yes"));
    if let Some(m) = mine.filter(|m| m.get(3).is_some_and(|c| !c.is_empty())) {
        let co = rows
            .iter()
            .filter(|r| {
                r.get(6).is_none_or(|c| c != "yes") && r.get(2) == m.get(2) && r.get(3) == m.get(3)
            })
            .count();
        s += &format!(" · {co} more on channel {}", m[3]);
    }
    s
}

/// "[WARN] HTTPS inspection: …" per check.
fn text(items: &[Item]) -> String {
    items
        .iter()
        .map(|i| {
            let tag = match i.status {
                Status::Ok => "OK",
                Status::Warn => "WARN",
                Status::Fail => "FAIL",
                Status::Unknown => "--",
            };
            format!("[{tag:>4}] {}: {}\n", i.check, i.detail)
        })
        .collect()
}

/// Results' few words for a run: what's wrong, else "all ok".
pub fn summary(rows: &[Vec<String>]) -> String {
    let bad: Vec<String> = rows
        .iter()
        .filter(|r| r.get(1).is_some_and(|s| s == "warn" || s == "fail"))
        .map(|r| match (r[0].as_str(), r[1].as_str()) {
            ("Captive portal", _) => "captive portal".to_string(),
            ("HTTPS inspection", _) => "HTTPS inspected".to_string(),
            ("Path MTU", _) => "MTU black hole".to_string(),
            ("VPN", _) => "through a VPN".to_string(),
            ("Wi-Fi", _) if r.get(2).is_some_and(|d| d.contains("weak:")) => {
                "weak Wi-Fi".to_string()
            }
            ("Wi-Fi", _) => "fair Wi-Fi".to_string(),
            ("Clock", "fail") => "clock way off".to_string(),
            ("Clock", _) => "clock drifting".to_string(),
            (c, s) => format!("{c} {s}"),
        })
        .collect();
    if bad.is_empty() {
        let unknown = rows
            .iter()
            .filter(|r| r.get(1).is_some_and(|s| s == "unknown"));
        match unknown.count() {
            0 => "all ok".into(),
            n if n == rows.len() => "couldn't check".into(),
            _ => "ok where checked".into(),
        }
    } else {
        bad.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_reads_as_a_table_and_a_few_words() {
        let mut t = NetCheck {
            run_started: Some("2026-11-11 07:00:00".into()),
            items: vec![
                Item {
                    check: "HTTPS inspection",
                    status: Status::Warn,
                    detail: "HTTPS is inspected here".into(),
                },
                Item {
                    check: "Clock",
                    status: Status::Ok,
                    detail: "under a second".into(),
                },
            ],
            ..Default::default()
        };
        let (started, text, table) = t.take_finished().unwrap();
        assert_eq!(started, "2026-11-11 07:00:00");
        assert!(text.starts_with("[WARN] HTTPS inspection: HTTPS is inspected here\n"));
        let table = table.unwrap();
        assert_eq!(table.rows[1], ["Clock", "ok", "under a second"]);
        assert_eq!(summary(&table.rows), "HTTPS inspected");
        assert!(t.take_finished().is_none(), "once");
        let row = |c: &str, s: &str| vec![c.to_string(), s.to_string(), String::new()];
        assert_eq!(
            summary(&[row("HTTPS inspection", "ok"), row("Clock", "ok")]),
            "all ok"
        );
        assert_eq!(
            summary(&[
                row("Captive portal", "fail"),
                row("HTTPS inspection", "unknown"),
                row("Path MTU", "warn")
            ]),
            "captive portal · MTU black hole"
        );
        // A full tunnel: the run measured the VPN.
        assert_eq!(
            summary(&[row("VPN", "warn"), row("Clock", "ok")]),
            "through a VPN"
        );
        let wifi = |d: &str| vec!["Wi-Fi".to_string(), "warn".into(), d.to_string()];
        assert_eq!(
            summary(&[wifi("signal -79 dBm (weak: expect drops")]),
            "weak Wi-Fi"
        );
        assert_eq!(
            summary(&[wifi("signal -71 dBm (fair: fine for")]),
            "fair Wi-Fi"
        );
        assert_eq!(summary(&[row("Clock", "fail")]), "clock way off");
        // Nearby Wi-Fi is reported, never a problem in the few words.
        assert_eq!(
            summary(&[vec![
                "Nearby Wi-Fi".into(),
                "ok".into(),
                "9 access points".into()
            ]]),
            "all ok"
        );
        assert!(on_wifi(&[vec![
            "Nearby Wi-Fi".into(),
            "ok".into(),
            String::new()
        ]]));
        assert!(!on_wifi(&[row("Clock", "ok")]));
        // A Wi-Fi scan: how many, and how many share the connected one's
        // channel.
        let ap = |band: &str, ch: &str, here: &str| {
            ["x", "02:00:5e:10:00:01", band, ch, "-60", "", here]
                .map(String::from)
                .to_vec()
        };
        let rows = [
            ap("5 GHz", "36", ""),
            ap("5 GHz", "36", "yes"),
            ap("5 GHz", "149", ""),
            ap("2.4 GHz", "36", ""),
        ];
        assert_eq!(
            scan_summary(&rows),
            "4 access points · 1 more on channel 36"
        );
        assert_eq!(scan_summary(&rows[2..3]), "1 access point");
        assert_eq!(
            summary(&[row("HTTPS inspection", "unknown"), row("Clock", "unknown")]),
            "couldn't check"
        );
    }

    #[test]
    fn full_scan_leaves_the_gateways_ports_alone_with_mgmt_ports_off() {
        assert!(gateway_ports(None, false).is_none());
        assert!(gateway_ports(None, true).is_none());
        assert!(matches!(
            gateway_ports(Some("192.0.2.1"), false),
            Some(GatewayPorts::Check(g)) if g == "192.0.2.1"
        ));
        let Some(GatewayPorts::Skipped(e)) = gateway_ports(Some("192.0.2.1"), true) else {
            panic!("Off: skipped, not checked");
        };
        // Listed in Results as a Port Check run that says why.
        assert_eq!(e.tool, "Port Check");
        assert!(log::TOOLS.iter().any(|(t, _)| *t == e.tool), "read back");
        assert!(e.text.contains("192.0.2.1"), "{}", e.text);
        assert_eq!(crate::results_ui::summarise(&e), PORTS_SKIPPED);
        // No target, so Run again (a real port check) isn't offered on it.
        assert!(e.target().is_none());
    }
}
