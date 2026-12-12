//! The domain controllers' clocks, for Network checks. A domain member
//! takes its time from a domain controller, and the domain's DCs from the
//! PDC emulator, so one DC on the wrong time breaks Kerberos sign-in for
//! everything that syncs to it, even when the computer running is-alive (a
//! tech's laptop, usually not joined) is right.
//!
//! The DCs come from DNS, as a member finds them: the SRV records
//! `_ldap._tcp.dc._msdcs.<domain>` and, for the PDC emulator,
//! `_ldap._tcp.pdc._msdcs.<domain>`, asked of this computer's own DNS
//! servers for the domain Windows was logged on to and the adapter's DNS
//! suffix. Each DC then gets one SNTP request, and so does a server on a
//! private address a DC says it syncs from (a firewall feeding the PDC,
//! say). Nothing is asked when there's no domain to look up, and no row is
//! shown when DNS lists no DCs for a domain this computer isn't logged on to.

use super::checks::{Item, Offset, Status, how_far};
use super::dnsq::{self, Data};
use super::ntp::{self, Health, Reply, Upstream};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

/// The most DCs asked: a big domain lists dozens, and these are the first
/// a member would try.
pub const MAX: usize = 8;

/// Within this, a DC is right (or two DCs agree); past `SKEW`, Kerberos
/// refuses a member that's that far off.
const CLOSE: f64 = 30.0;
const SKEW: f64 = 300.0;

/// One NTP server asked, and what came back.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub ip: Ipv4Addr,
    pub got: Result<Reply, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dc {
    /// Its DNS name, from the SRV record.
    pub name: String,
    /// It holds the PDC emulator role: the domain's time comes from it.
    pub pdc: bool,
    /// None when its name has no IPv4 address in DNS.
    pub at: Option<Probe>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub domain: String,
    /// How many DCs DNS listed; `dcs` holds the first `MAX` (the PDC
    /// emulator always among them).
    pub listed: usize,
    pub dcs: Vec<Dc>,
    /// Servers on private addresses that DCs say they sync from, not DCs
    /// themselves.
    pub feeds: Vec<Probe>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Looked {
    /// No domain to look up: no suffix, not logged on to one.
    NoDomain,
    /// DNS here listed no DCs for these domains.
    NotListed(Vec<String>),
    Found(Found),
}

/// The domains worth asking about, in order: the one Windows was logged on
/// to, then the adapter's DNS suffix. Lower case, each once.
pub fn domains(logged_on: Option<&str>, suffix: Option<&str>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for d in [logged_on, suffix].into_iter().flatten() {
        let d = d.trim().trim_end_matches('.').to_ascii_lowercase();
        let ok = !d.is_empty()
            && d.len() <= 253
            && d.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_');
        if ok && !v.contains(&d) {
            v.push(d);
        }
    }
    v
}

/// SRV targets in the order a client tries them: priority, then weight
/// (heaviest first), then name.
fn targets(msg: &dnsq::Msg) -> Vec<String> {
    let mut v: Vec<(u16, u16, String)> = msg
        .of(dnsq::SRV)
        .filter_map(|d| match d {
            Data::Srv {
                prio,
                weight,
                target,
                ..
            } => {
                let t = super::sanitize(target.trim_end_matches('.'));
                // "." is "no such service here".
                (!t.is_empty()).then_some((*prio, *weight, t.to_ascii_lowercase()))
            }
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| (a.0, std::cmp::Reverse(a.1), &a.2).cmp(&(b.0, std::cmp::Reverse(b.1), &b.2)));
    v.dedup_by(|a, b| a.2 == b.2);
    v.into_iter().map(|t| t.2).collect()
}

/// The DCs, PDC emulator first, at most `MAX`; and how many were listed.
pub fn pick(mut all: Vec<String>, pdc: Option<&str>) -> (Vec<(String, bool)>, usize) {
    let listed = all.len();
    if let Some(p) = pdc {
        all.retain(|n| n != p);
        all.insert(0, p.to_string());
    }
    let v = all
        .into_iter()
        .take(MAX)
        .map(|n| {
            let is = Some(n.as_str()) == pdc;
            (n, is)
        })
        .collect();
    (v, listed.max(pdc.map_or(0, |_| 1)))
}

/// A probe's failure in words.
fn failed(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "no answer on UDP 123".into(),
        io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset => {
            "nothing listens on UDP 123 (port unreachable)".into()
        }
        _ => e.to_string(),
    }
}

fn probe(ip: Ipv4Addr, wait: Duration) -> Probe {
    Probe {
        ip,
        got: ntp::query(SocketAddr::new(IpAddr::V4(ip), 123), wait).map_err(|e| failed(&e)),
    }
}

/// Find the DCs through this computer's DNS servers and ask each its time.
pub fn look(domains: &[String], servers: &[IpAddr], wait: Duration) -> Looked {
    if domains.is_empty() {
        return Looked::NoDomain;
    }
    for d in domains {
        for &s in servers {
            let dns = dnsq::Client::new(SocketAddr::new(s, 53));
            let Ok(m) = dns.ask(&format!("_ldap._tcp.dc._msdcs.{d}"), dnsq::SRV) else {
                continue;
            };
            let all = targets(&m);
            if all.is_empty() {
                continue;
            }
            let pdc = dns
                .ask(&format!("_ldap._tcp.pdc._msdcs.{d}"), dnsq::SRV)
                .ok()
                .and_then(|m| targets(&m).into_iter().next());
            let (picked, listed) = pick(all, pdc.as_deref());
            return Looked::Found(ask(d, &dns, picked, listed, wait));
        }
    }
    Looked::NotListed(domains.to_vec())
}

/// Each DC's address and time, then the private servers they sync from.
fn ask(
    domain: &str,
    dns: &dnsq::Client,
    picked: Vec<(String, bool)>,
    listed: usize,
    wait: Duration,
) -> Found {
    let dcs: Vec<Dc> = std::thread::scope(|s| {
        let hs: Vec<_> = picked
            .into_iter()
            .map(|(name, pdc)| {
                s.spawn(move || {
                    let ip = dns.ask(&name, dnsq::A).ok().and_then(|m| {
                        m.ips().into_iter().find_map(|ip| match ip {
                            IpAddr::V4(v4) => Some(v4),
                            IpAddr::V6(_) => None,
                        })
                    });
                    Dc {
                        at: ip.map(|ip| probe(ip, wait)),
                        name,
                        pdc,
                    }
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let feeds: Vec<Probe> = std::thread::scope(|s| {
        let hs: Vec<_> = feeds_of(&dcs)
            .into_iter()
            .map(|ip| s.spawn(move || probe(ip, wait)))
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    Found {
        domain: domain.to_string(),
        listed,
        dcs,
        feeds,
    }
}

/// The private addresses DCs say they sync from that aren't DCs: the
/// firewall or appliance feeding the domain its time.
pub fn feeds_of(dcs: &[Dc]) -> Vec<Ipv4Addr> {
    let mine: Vec<Ipv4Addr> = dcs.iter().filter_map(|d| Some(d.at.as_ref()?.ip)).collect();
    let mut v: Vec<Ipv4Addr> = dcs
        .iter()
        .filter_map(|d| match d.at.as_ref()?.got.as_ref().ok()?.upstream()? {
            Upstream::Server(ip) if ip.is_private() && !mine.contains(&ip) => Some(ip),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The DCs' addresses, where any were found.
pub fn ips(l: &Looked) -> Vec<Ipv4Addr> {
    match l {
        Looked::Found(f) => f
            .dcs
            .iter()
            .filter_map(|d| Some(d.at.as_ref()?.ip))
            .collect(),
        _ => Vec::new(),
    }
}

/// "dc01" from "dc01.corp.example.com".
fn short(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// How one server keeps time, in words, and how bad that is. `me` is this
/// computer's own offset (None when nothing could measure it); `names`
/// puts a name to an upstream address.
fn verdict(
    got: &Result<Reply, String>,
    me: Option<&Offset>,
    names: &dyn Fn(Ipv4Addr) -> Option<String>,
) -> (Status, String) {
    let r = match got {
        Ok(r) => r,
        Err(e) => return (Status::Warn, format!("{e}: nothing can sync from it here")),
    };
    let mut status = Status::Ok;
    let mut words: Vec<String> = Vec::new();
    // Its time against the real time where this computer's own offset is
    // known, else against this computer.
    match (r.health(), r.offset) {
        (Health::Refused(k), _) => {
            return (Status::Warn, format!("refused to answer ({k})"));
        }
        (Health::Unsynced, _) => {
            return (
                Status::Warn,
                "says it isn't synchronized: whatever syncs from it may refuse its time and \
                 drift on its own"
                    .into(),
            );
        }
        (_, None) => words.push("sent no time".into()),
        (_, Some(o)) => match me {
            Some(m) => {
                let off = m.secs - o;
                words.push(how_far(off));
                if off.abs() > SKEW {
                    status = Status::Fail;
                } else if off.abs() > CLOSE {
                    status = Status::Warn;
                }
            }
            None => words.push(format!("{} against this computer", how_far(-o))),
        },
    }
    match r.upstream() {
        Some(Upstream::Clock(c)) if c == "LOCL" => {
            words.push("on its own clock (Local CMOS Clock): nothing corrects its drift".into());
            status = status.max_with(Status::Warn);
        }
        Some(Upstream::Clock(c)) => words.push(format!("a reference clock ({c})")),
        Some(Upstream::Server(ip)) => match names(ip) {
            Some(n) => words.push(format!("syncs from {ip} ({n})")),
            None => words.push(format!("syncs from {ip}")),
        },
        None => {}
    }
    (status, words.join(", "))
}

trait Worst {
    fn max_with(self, other: Status) -> Status;
}

impl Worst for Status {
    /// The worse of two; Unknown counts as better than a warning.
    fn max_with(self, other: Status) -> Status {
        let rank = |s: Status| match s {
            Status::Ok => 0,
            Status::Unknown => 1,
            Status::Warn => 2,
            Status::Fail => 3,
        };
        if rank(other) > rank(self) {
            other
        } else {
            self
        }
    }
}

/// The Network checks row, or None when there's nothing to say: no domain,
/// or DNS lists no DCs for a domain this computer isn't logged on to.
pub fn judge(
    looked: &Looked,
    logged_on: Option<&str>,
    me: Option<&Offset>,
    gateway: Option<Ipv4Addr>,
) -> Option<Item> {
    let check = "Domain controllers' time";
    let f = match looked {
        Looked::NoDomain => return None,
        Looked::NotListed(ds) => {
            let on = logged_on?.to_ascii_lowercase();
            ds.contains(&on).then_some(())?;
            return Some(Item {
                check,
                status: Status::Unknown,
                detail: format!(
                    "This computer is logged on to {on}, but its DNS servers list no domain \
                     controllers for it (_ldap._tcp.dc._msdcs.{on}): it's off the domain's \
                     network, or this network's DNS isn't the domain's."
                ),
            });
        }
        Looked::Found(f) => f,
    };
    let names = |ip: Ipv4Addr| -> Option<String> {
        if let Some(d) = f
            .dcs
            .iter()
            .find(|d| d.at.as_ref().is_some_and(|p| p.ip == ip))
        {
            return Some(short(&d.name).to_string());
        }
        (Some(ip) == gateway).then(|| "the gateway".to_string())
    };
    let mut status = Status::Ok;
    let mut lines: Vec<String> = Vec::new();
    for d in &f.dcs {
        let role = if d.pdc { ", PDC emulator" } else { "" };
        let Some(p) = &d.at else {
            status = status.max_with(Status::Warn);
            lines.push(format!(
                "{}{role}: its name has no IPv4 address in DNS",
                short(&d.name)
            ));
            continue;
        };
        let (s, mut w) = verdict(&p.got, me, &names);
        if d.pdc && matches!(&p.got, Ok(r) if r.health() == Health::OwnClock) {
            w += "; the whole domain takes its time from it";
        }
        status = status.max_with(s);
        lines.push(format!("{} ({}{role}): {w}", short(&d.name), p.ip));
    }
    for p in &f.feeds {
        let (s, w) = verdict(&p.got, me, &names);
        status = status.max_with(s);
        let who: Vec<&str> = f
            .dcs
            .iter()
            .filter(|d| {
                d.at.as_ref().and_then(|a| a.got.as_ref().ok()?.upstream())
                    == Some(Upstream::Server(p.ip))
            })
            .map(|d| short(&d.name))
            .collect();
        let gw = if Some(p.ip) == gateway {
            ", the gateway"
        } else {
            ""
        };
        lines.push(format!(
            "{}{gw}, which {} syncs from: {w}",
            p.ip,
            who.join(" and ")
        ));
    }
    // DCs that disagree: a member gets whichever one it asked.
    let times: Vec<f64> = f
        .dcs
        .iter()
        .filter_map(|d| {
            let r = d.at.as_ref()?.got.as_ref().ok()?;
            matches!(r.health(), Health::Synced | Health::OwnClock).then_some(-(r.offset?))
        })
        .collect();
    let spread = if times.len() > 1 {
        let hi = times.iter().copied().fold(f64::MIN, f64::max);
        let lo = times.iter().copied().fold(f64::MAX, f64::min);
        hi - lo
    } else {
        0.0
    };
    let many = if f.listed > f.dcs.len() {
        format!(
            "{} lists {} domain controllers; the first {} were asked",
            f.domain,
            f.listed,
            f.dcs.len()
        )
    } else if f.listed == 1 {
        format!("{} lists 1 domain controller", f.domain)
    } else {
        format!("{} lists {} domain controllers", f.domain, f.listed)
    };
    let mut detail = format!("{many}. {}.", lines.join("; "));
    if spread > CLOSE {
        status = status.max_with(if spread > SKEW {
            Status::Fail
        } else {
            Status::Warn
        });
        detail += &format!(
            " They disagree by {}: members that sync to different DCs get different time{}.",
            how_far(spread).trim_end_matches(" fast"),
            if spread > SKEW {
                ", and past 5 minutes sign-in fails against the other DCs"
            } else {
                ""
            }
        );
    }
    detail += &match me {
        Some(m) => format!(
            " Measured against this computer's clock, which is {} ({}).",
            how_far(m.secs),
            m.from
        ),
        None => " Nothing on the internet answered, so each is against this computer's clock: \
                  if this computer is right, so are the numbers."
            .into(),
    };
    if status != Status::Ok {
        detail += " On a DC, w32tm /query /status shows its source; the PDC emulator \
                   should sync from a reliable server, the other DCs from the domain \
                   (w32tm /config /syncfromflags:domhier /update).";
    }
    Some(Item {
        check,
        status,
        detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(stratum: u8, refid: [u8; 4], offset: f64) -> Reply {
        Reply {
            leap: 0,
            stratum,
            refid,
            offset: Some(offset),
        }
    }

    fn dc(name: &str, last: u8, pdc: bool, got: Result<Reply, String>) -> Dc {
        Dc {
            name: format!("{name}.corp.example.com"),
            pdc,
            at: Some(Probe {
                ip: Ipv4Addr::new(192, 0, 2, last),
                got,
            }),
        }
    }

    fn found(dcs: Vec<Dc>, feeds: Vec<Probe>) -> Looked {
        Looked::Found(Found {
            domain: "corp.example.com".into(),
            listed: dcs.len(),
            dcs,
            feeds,
        })
    }

    fn me(secs: f64) -> Offset {
        Offset {
            secs,
            from: "against time.example".into(),
        }
    }

    #[test]
    fn domains_to_ask() {
        assert_eq!(
            domains(Some("CORP.EXAMPLE.COM"), Some("corp.example.com.")),
            ["corp.example.com"]
        );
        assert_eq!(
            domains(None, Some("office.example.net")),
            ["office.example.net"]
        );
        assert!(domains(None, Some("bad name;rm")).is_empty());
        assert!(domains(None, None).is_empty());
    }

    #[test]
    fn the_pdc_comes_first_and_is_always_asked() {
        let all: Vec<String> = (1..=10)
            .map(|i| format!("dc{i:02}.corp.example.com"))
            .collect();
        let (v, listed) = pick(all, Some("dc10.corp.example.com"));
        assert_eq!(listed, 10);
        assert_eq!(v.len(), MAX);
        assert_eq!(v[0], ("dc10.corp.example.com".into(), true));
        assert!(v[1..].iter().all(|(_, pdc)| !pdc));
    }

    #[test]
    fn srv_targets_sort_as_a_client_tries_them() {
        let srv = |prio, weight, target: &str| dnsq::Rr {
            name: "_ldap._tcp.dc._msdcs.corp.example.com".into(),
            rtype: dnsq::SRV,
            data: Data::Srv {
                prio,
                weight,
                port: 389,
                target: target.into(),
            },
        };
        let m = dnsq::Msg {
            answers: vec![
                srv(10, 100, "DC02.corp.example.com."),
                srv(0, 100, "dc01.corp.example.com."),
                srv(0, 100, "dc01.corp.example.com."),
                srv(0, 0, "."),
            ],
            ..Default::default()
        };
        assert_eq!(
            targets(&m),
            ["dc01.corp.example.com", "dc02.corp.example.com"]
        );
    }

    #[test]
    fn healthy_dcs_are_fine() {
        let l = found(
            vec![
                dc("dc01", 10, true, Ok(reply(2, [192, 0, 2, 200], 0.1))),
                dc("dc02", 11, false, Ok(reply(3, [192, 0, 2, 10], -0.2))),
            ],
            vec![],
        );
        let r = judge(&l, None, Some(&me(0.0)), None).unwrap();
        assert_eq!(r.status, Status::Ok, "{}", r.detail);
        assert!(
            r.detail
                .contains("dc02 (192.0.2.11): within a second, syncs from 192.0.2.10 (dc01)"),
            "{}",
            r.detail
        );
        assert!(r.detail.contains("PDC emulator"));
        assert!(!r.detail.contains("w32tm"), "no advice when all is well");
    }

    #[test]
    fn a_pdc_on_its_own_clock_is_called_out_even_while_its_right() {
        let l = found(
            vec![dc("dc01", 10, true, Ok(reply(1, *b"LOCL", 0.5)))],
            vec![],
        );
        let r = judge(&l, None, Some(&me(0.0)), None).unwrap();
        assert_eq!(r.status, Status::Warn);
        assert!(r.detail.contains("Local CMOS Clock"), "{}", r.detail);
        assert!(r.detail.contains("whole domain"), "{}", r.detail);
        assert!(r.detail.contains("w32tm"), "{}", r.detail);
    }

    #[test]
    fn a_dc_off_by_minutes_fails_measured_against_the_real_time() {
        // This computer is 2 s fast; the DC answered that we're 7 min
        // ahead of it: the DC is about 7 min slow.
        let l = found(
            vec![dc("dc01", 10, true, Ok(reply(1, *b"LOCL", 422.0)))],
            vec![],
        );
        let r = judge(&l, None, Some(&me(2.0)), None).unwrap();
        assert_eq!(r.status, Status::Fail);
        assert!(r.detail.contains("7 min slow"), "{}", r.detail);
        // Without the internet: against this computer, not judged by size.
        let r = judge(&l, None, None, None).unwrap();
        assert!(r.detail.contains("against this computer"), "{}", r.detail);
        assert_eq!(r.status, Status::Warn, "the CMOS clock is still a warning");
    }

    #[test]
    fn dcs_that_disagree_are_a_finding_on_their_own() {
        let l = found(
            vec![
                dc("dc01", 10, true, Ok(reply(2, [192, 0, 2, 200], 0.0))),
                dc("dc02", 11, false, Ok(reply(2, [192, 0, 2, 200], 100.0))),
            ],
            vec![],
        );
        // No reference: each DC unjudged by size, but they're 100 s apart.
        let r = judge(&l, None, None, None).unwrap();
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(r.detail.contains("disagree by 100 s"), "{}", r.detail);
    }

    #[test]
    fn silent_unsynced_and_unresolved_dcs_warn() {
        let mut unsynced = reply(0, [0; 4], 0.0);
        unsynced.leap = 3;
        let l = Looked::Found(Found {
            domain: "corp.example.com".into(),
            listed: 12,
            dcs: vec![
                dc("dc01", 10, true, Err("no answer on UDP 123".into())),
                dc("dc02", 11, false, Ok(unsynced)),
                Dc {
                    name: "dc03.corp.example.com".into(),
                    pdc: false,
                    at: None,
                },
            ],
            feeds: vec![],
        });
        let r = judge(&l, None, Some(&me(0.0)), None).unwrap();
        assert_eq!(r.status, Status::Warn);
        for want in [
            "lists 12 domain controllers; the first 3 were asked",
            "no answer on UDP 123",
            "isn't synchronized",
            "no IPv4 address",
        ] {
            assert!(r.detail.contains(want), "{want}: {}", r.detail);
        }
    }

    #[test]
    fn the_server_feeding_the_pdc_is_asked_too() {
        let dcs = vec![
            dc("dc01", 10, true, Ok(reply(3, [192, 0, 2, 1], 0.0))),
            // Another DC as a source isn't a feed, nor is a public server.
            dc("dc02", 11, false, Ok(reply(4, [192, 0, 2, 10], 0.0))),
        ];
        assert_eq!(
            feeds_of(&dcs),
            Vec::<Ipv4Addr>::new(),
            "192.0.2.x isn't private"
        );
        let dcs = vec![
            dc("dc01", 10, true, Ok(reply(3, [10, 0, 0, 1], 0.0))),
            dc("dc02", 11, false, Ok(reply(4, [192, 0, 2, 10], 0.0))),
        ];
        assert_eq!(feeds_of(&dcs), [Ipv4Addr::new(10, 0, 0, 1)]);
        let l = found(
            dcs,
            vec![Probe {
                ip: Ipv4Addr::new(10, 0, 0, 1),
                got: Ok(reply(1, *b"LOCL", 0.0)),
            }],
        );
        let r = judge(&l, None, Some(&me(0.0)), Some(Ipv4Addr::new(10, 0, 0, 1))).unwrap();
        assert_eq!(r.status, Status::Warn);
        assert!(
            r.detail.contains(
                "10.0.0.1, the gateway, which dc01 syncs from: within a second, on its own clock"
            ),
            "{}",
            r.detail
        );
    }

    #[test]
    fn no_row_without_a_domain_and_a_note_when_logged_on_but_not_listed() {
        assert_eq!(judge(&Looked::NoDomain, None, None, None), None);
        let nl = Looked::NotListed(vec!["corp.example.com".into()]);
        assert_eq!(judge(&nl, None, None, None), None, "a suffix alone: quiet");
        let r = judge(&nl, Some("CORP.EXAMPLE.COM"), None, None).unwrap();
        assert_eq!(r.status, Status::Unknown);
        assert!(r.detail.contains("_ldap._tcp.dc._msdcs.corp.example.com"));
    }

    /// Against a real domain: `IS_ALIVE_DOMAIN=corp.example.com cargo test
    /// -- --ignored live_dc_time --nocapture`
    #[test]
    #[ignore = "needs a domain"]
    fn live_dc_time() {
        let d = std::env::var("IS_ALIVE_DOMAIN").unwrap_or_default();
        let l = look(
            &domains(None, Some(&d)),
            &dnsq::system_servers(),
            Duration::from_secs(2),
        );
        println!("{l:#?}");
        println!("{:#?}", judge(&l, Some(&d), None, None));
    }
}
