//! Split DNS, for Network checks: whether this network's own DNS answers
//! the site's public names differently from the internet, and whether that
//! breaks something. Deliberate split DNS (a server's private address
//! inside, its public one outside) is shown, not judged. What breaks is
//! judged:
//!
//! - **Missing inside**: a name the internet has that this network's DNS
//!   says doesn't exist. The classic is an Active Directory domain named
//!   after the public one: its internal zone answers for every name under
//!   it, so `www` or `autodiscover` exist only if someone added them inside
//!   too ("the website works on my phone, not at my desk").
//! - **The domain controllers**: the bare domain answering inside with the
//!   DCs' addresses (AD's own records), so `https://example.com` opens a DC.
//! - **An old record**: this network's DNS holds its own copy of the zone
//!   (its answer is authoritative) and gives a different public address
//!   from the internet's: a server moved and the inside copy wasn't updated.
//!
//! The zone comes from the domain Windows was logged on to and the
//! adapter's DNS suffix: the public zone that holds it (`example.com` for
//! `ad.example.com`), read from a public resolver's SOA. A few names in it
//! are asked of this network's own DNS servers and of a public resolver: the
//! zone itself, www, mail, autodiscover and its MX hosts inside the zone. A
//! difference where this network's DNS only forwards (its answer isn't
//! authoritative) is a CDN or a cache, not split DNS, and isn't judged.
//! A "public" answer that is authoritative means the network redirects
//! outbound DNS to its own server: then there's no outside view, and the
//! row says so instead of reporting that everything agrees.

use super::checks::{Item, Status};
use super::dnsq::{self, Data};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

/// Public resolvers, asked in turn.
pub const PUBLIC: [Ipv4Addr; 3] = [
    Ipv4Addr::new(1, 1, 1, 1),
    Ipv4Addr::new(8, 8, 8, 8),
    Ipv4Addr::new(9, 9, 9, 9),
];

/// Names asked under the zone, besides the zone itself and its MX hosts.
const LABELS: [&str; 3] = ["www", "mail", "autodiscover"];

/// The most names asked.
const MAX: usize = 8;

/// Two-label public suffixes: a zone found at one of these is a registry's,
/// not the site's.
const SUFFIXES: [&str; 16] = [
    "co.uk", "org.uk", "ac.uk", "gov.uk", "com.au", "net.au", "org.au", "co.nz", "org.nz", "co.za",
    "com.br", "co.jp", "com.mx", "co.in", "com.sg", "com.cn",
];

/// What one server said about a name's IPv4 address.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Its addresses, sorted; empty when the name doesn't exist or has no
    /// A record.
    pub addrs: Vec<Ipv4Addr>,
    /// The server answered from a zone of its own.
    pub aa: bool,
}

/// One name, inside and outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub name: String,
    pub inside: Result<Seen, String>,
    pub outside: Result<Seen, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Looked {
    pub zone: String,
    /// This network's DNS server that answered.
    pub inside: IpAddr,
    /// The public resolver that answered.
    pub public: Ipv4Addr,
    pub pairs: Vec<Pair>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// No domain, or none of them is on the internet (corp.local).
    NoZone,
    /// No public resolver answered: DNS goes out only through this
    /// network's own servers.
    NoPublic(String),
    /// This computer's DNS servers are public resolvers: there's no inside
    /// view to compare.
    PublicInside(IpAddr),
    /// None of this network's DNS servers answered.
    NoInside(String),
    Looked(Looked),
}

/// The public zone holding `domain`, from an SOA answer: the SOA's own
/// name, or for a name that doesn't exist publicly the SOA in the
/// authority section. None for a TLD or a registry's suffix.
pub fn zone_of(msg: &dnsq::Msg) -> Option<String> {
    let rr = msg
        .answers
        .iter()
        .chain(&msg.authority)
        .find(|r| r.rtype == dnsq::SOA && matches!(r.data, Data::Soa { .. }))?;
    let z = super::sanitize(rr.name.trim_end_matches('.')).to_ascii_lowercase();
    (z.split('.').count() >= 2 && !SUFFIXES.contains(&z.as_str())).then_some(z)
}

/// What a server's answer to an A query says, or why it didn't answer.
fn seen(r: std::io::Result<dnsq::Msg>) -> Result<Seen, String> {
    let m = r.map_err(|e| match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "no answer".to_string(),
        _ => e.to_string(),
    })?;
    let mut addrs: Vec<Ipv4Addr> = m
        .of(dnsq::A)
        .filter_map(|d| match d {
            Data::A(ip) => Some(*ip),
            _ => None,
        })
        .collect();
    addrs.sort_unstable();
    addrs.dedup();
    Ok(Seen { addrs, aa: m.aa })
}

/// The names to ask: the zone, the usual names under it, and its MX hosts
/// inside the zone (a hosted mail service's aren't the site's to split).
pub fn names(zone: &str, mx: &[String]) -> Vec<String> {
    let mut v = vec![zone.to_string()];
    v.extend(LABELS.iter().map(|l| format!("{l}.{zone}")));
    for m in mx {
        let m = m.trim_end_matches('.').to_ascii_lowercase();
        if m.ends_with(&format!(".{zone}")) && !v.contains(&m) {
            v.push(m);
        }
    }
    v.truncate(MAX);
    v
}

/// The first of `servers` that answers a query for `zone`'s SOA.
fn first_answering(servers: &[IpAddr], zone: &str, wait: Duration) -> Option<dnsq::Client> {
    servers.iter().find_map(|&s| {
        let mut c = dnsq::Client::new(SocketAddr::new(s, 53));
        c.timeout = wait;
        c.ask(zone, dnsq::SOA).ok().map(|_| c)
    })
}

/// Ask this network's DNS (`inside`, its servers in order) and a public
/// resolver about the site's public names.
pub fn look(domains: &[String], inside: &[IpAddr], wait: Duration) -> Outcome {
    if domains.is_empty() {
        return Outcome::NoZone;
    }
    let publics: Vec<IpAddr> = PUBLIC.iter().map(|&p| IpAddr::V4(p)).collect();
    let Some(public) = first_answering(&publics, &domains[0], wait) else {
        return Outcome::NoPublic("no public resolver (1.1.1.1, 8.8.8.8, 9.9.9.9) answered".into());
    };
    let Some(zone) = domains
        .iter()
        .find_map(|d| zone_of(&public.ask(d, dnsq::SOA).ok()?))
    else {
        return Outcome::NoZone;
    };
    if let Some(&p) = inside.iter().find(|ip| publics.contains(ip)) {
        return Outcome::PublicInside(p);
    }
    let Some(local) = first_answering(inside, &zone, wait) else {
        return Outcome::NoInside(if inside.is_empty() {
            "this computer has no DNS servers".into()
        } else {
            "none of this network's DNS servers answered".into()
        });
    };
    let mx: Vec<String> = public
        .ask(&zone, dnsq::MX)
        .map(|m| {
            m.of(dnsq::MX)
                .filter_map(|d| match d {
                    Data::Mx(_, host) => Some(host.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let names = names(&zone, &mx);
    let pairs = std::thread::scope(|s| {
        let hs: Vec<_> = names
            .into_iter()
            .map(|name| {
                let (local, public) = (&local, &public);
                s.spawn(move || Pair {
                    inside: seen(local.ask(&name, dnsq::A)),
                    outside: seen(public.ask(&name, dnsq::A)),
                    name,
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let as_v4 = |s: SocketAddr| match s.ip() {
        IpAddr::V4(v) => v,
        IpAddr::V6(_) => Ipv4Addr::UNSPECIFIED,
    };
    Outcome::Looked(Looked {
        zone,
        inside: local.server.ip(),
        public: as_v4(public.server),
        pairs,
    })
}

/// What one name's two answers amount to.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// Both agree, or the name exists nowhere, or a server didn't answer.
    Same,
    /// Only this network has it: an internal name, fine.
    InsideOnly,
    /// Private inside, public outside: split DNS on purpose.
    Split,
    /// The internet has it; this network's DNS says it doesn't exist.
    Missing,
    /// Inside it's the domain controllers.
    Dcs,
    /// This network's own zone gives another public address.
    Old,
    /// Different public answers through a forwarder: a CDN or a cache.
    Cdn,
}

fn kind(p: &Pair, dcs: &[Ipv4Addr]) -> Kind {
    let (Ok(i), Ok(o)) = (&p.inside, &p.outside) else {
        return Kind::Same;
    };
    if i.addrs == o.addrs {
        return Kind::Same;
    }
    if o.addrs.is_empty() {
        return Kind::InsideOnly;
    }
    if i.addrs.is_empty() {
        return Kind::Missing;
    }
    if !dcs.is_empty() && i.addrs.iter().all(|a| dcs.contains(a)) {
        return Kind::Dcs;
    }
    let private = |a: &Ipv4Addr| a.is_private() || a.is_loopback() || a.is_link_local();
    if i.addrs.iter().all(private) {
        Kind::Split
    } else if i.aa {
        Kind::Old
    } else {
        Kind::Cdn
    }
}

fn list(a: &[Ipv4Addr]) -> String {
    let v: Vec<String> = a.iter().map(Ipv4Addr::to_string).collect();
    v.join(", ")
}

/// "www" for www.example.com, the zone itself as it is.
fn label<'a>(name: &'a str, zone: &str) -> &'a str {
    name.strip_suffix(&format!(".{zone}")).unwrap_or(name)
}

/// The Network checks row, or None when there's no public zone to look at
/// (no domain, or an internal-only one such as corp.local).
pub fn judge(o: &Outcome, dcs: &[Ipv4Addr]) -> Option<Item> {
    let check = "Split DNS";
    let unknown = |detail: String| {
        Some(Item {
            check,
            status: Status::Unknown,
            detail,
        })
    };
    let l = match o {
        Outcome::NoZone => return None,
        Outcome::NoPublic(why) => {
            return unknown(format!(
                "Not compared: {why}, so DNS goes out only through this network's own servers \
                 and there's no outside view to compare with."
            ));
        }
        Outcome::PublicInside(ip) => {
            return unknown(format!(
                "Not compared: this computer asks a public resolver ({ip}) directly, so there's \
                 no inside view. Inside names (an Active Directory domain) can't resolve that \
                 way either."
            ));
        }
        Outcome::NoInside(why) => return unknown(format!("Not compared: {why}.")),
        Outcome::Looked(l) => l,
    };
    // A public resolver never answers from a zone of its own for someone
    // else's domain: this one is this network's DNS in disguise.
    if l.pairs
        .iter()
        .any(|p| p.outside.as_ref().is_ok_and(|s| s.aa))
    {
        return unknown(format!(
            "Not compared: {} answered for {} from a zone of its own, which a public resolver \
             never does. This network redirects outbound DNS to its own server, so every \
             answer is the inside one and split DNS can't be seen from here.",
            l.public, l.zone
        ));
    }
    let z = &l.zone;
    let mut status = Status::Ok;
    let mut found: Vec<String> = Vec::new();
    let mut split: Vec<String> = Vec::new();
    let mut agree: Vec<&str> = Vec::new();
    let mut quiet: Vec<String> = Vec::new();
    for p in &l.pairs {
        let n = label(&p.name, z);
        let (i, o) = match (&p.inside, &p.outside) {
            (Ok(i), Ok(o)) => (&i.addrs, &o.addrs),
            (Err(e), _) => {
                quiet.push(format!("{n}: this network's DNS gave {e}"));
                continue;
            }
            (_, Err(e)) => {
                quiet.push(format!("{n}: the public resolver gave {e}"));
                continue;
            }
        };
        match kind(p, dcs) {
            Kind::Same if !i.is_empty() => agree.push(n),
            Kind::Same => {}
            Kind::InsideOnly => split.push(format!("{n} exists only inside ({})", list(i))),
            Kind::Split => split.push(format!("{n} is {} inside, {} outside", list(i), list(o))),
            Kind::Cdn => split.push(format!(
                "{n} differs ({} here, {} outside) through a forwarder: a CDN or a cache, \
                 not this network's zone",
                list(i),
                list(o)
            )),
            Kind::Missing => {
                status = Status::Warn;
                found.push(format!(
                    "{n} is {} on the internet, but this network's DNS says it doesn't exist: \
                     add it to the internal {z} zone (its public address, or the server's \
                     private one)",
                    list(o)
                ));
            }
            Kind::Dcs => {
                status = Status::Warn;
                found.push(format!(
                    "{n} is the domain controllers inside ({}) but {} outside: a browser \
                     here opening http://{} reaches a DC, not the website",
                    list(i),
                    list(o),
                    p.name
                ));
            }
            Kind::Old => {
                status = Status::Warn;
                found.push(format!(
                    "{n} is {} in this network's own copy of {z} but {} on the internet: an old \
                     record inside, or a different server on purpose",
                    list(i),
                    list(o)
                ));
            }
        }
    }
    // Whether this network's DNS holds the zone itself: any answer it gave
    // from a zone of its own.
    let own = l
        .pairs
        .iter()
        .any(|p| p.inside.as_ref().is_ok_and(|s| s.aa));
    let mut detail = if own {
        format!(
            "This network's DNS ({}) holds its own copy of {z}: split DNS, compared with {}.",
            l.inside, l.public
        )
    } else {
        format!(
            "This network's DNS ({}) forwards {z} to the internet, compared with {}.",
            l.inside, l.public
        )
    };
    for f in &found {
        detail += &format!(" {f}.");
    }
    if !split.is_empty() {
        detail += &format!(" Split: {}.", split.join("; "));
    }
    if !agree.is_empty() {
        detail += &format!(" The same inside and out: {}.", agree.join(", "));
    }
    if !quiet.is_empty() {
        detail += &format!(" Not compared: {}.", quiet.join("; "));
    }
    if found.is_empty() && split.is_empty() && agree.is_empty() && quiet.is_empty() {
        detail += &format!(" None of {} exists inside or out.", {
            let v: Vec<&str> = l.pairs.iter().map(|p| label(&p.name, z)).collect();
            v.join(", ")
        });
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

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    fn at(addrs: &[&str], aa: bool) -> Result<Seen, String> {
        Ok(Seen {
            addrs: addrs.iter().map(|a| ip(a)).collect(),
            aa,
        })
    }

    fn pair(name: &str, inside: Result<Seen, String>, outside: Result<Seen, String>) -> Pair {
        Pair {
            name: name.into(),
            inside,
            outside,
        }
    }

    fn looked(pairs: Vec<Pair>) -> Outcome {
        Outcome::Looked(Looked {
            zone: "example.com".into(),
            inside: "192.0.2.53".parse().unwrap(),
            public: ip("1.1.1.1"),
            pairs,
        })
    }

    fn soa(name: &str) -> dnsq::Rr {
        dnsq::Rr {
            name: name.into(),
            rtype: dnsq::SOA,
            data: Data::Soa {
                mname: "ns1.example.net".into(),
                serial: 1,
            },
        }
    }

    #[test]
    fn the_public_zone_comes_from_the_soa() {
        let here = dnsq::Msg {
            answers: vec![soa("example.com.")],
            ..Default::default()
        };
        assert_eq!(zone_of(&here).as_deref(), Some("example.com"));
        // ad.example.com isn't public: NXDOMAIN with example.com's SOA.
        let under = dnsq::Msg {
            rcode: dnsq::NXDOMAIN,
            authority: vec![soa("Example.COM")],
            ..Default::default()
        };
        assert_eq!(zone_of(&under).as_deref(), Some("example.com"));
        // corp.local: the root's SOA. A registry's suffix isn't the site's.
        for z in [".", "local", "co.uk"] {
            let m = dnsq::Msg {
                rcode: dnsq::NXDOMAIN,
                authority: vec![soa(z)],
                ..Default::default()
            };
            assert_eq!(zone_of(&m), None, "{z}");
        }
    }

    #[test]
    fn names_asked() {
        let v = names(
            "example.com",
            &[
                "mx1.example.com.".into(),
                "example-com.mail.protection.example.net.".into(),
                "MAIL.example.com.".into(),
            ],
        );
        assert_eq!(
            v,
            [
                "example.com",
                "www.example.com",
                "mail.example.com",
                "autodiscover.example.com",
                "mx1.example.com"
            ]
        );
    }

    #[test]
    fn an_internal_zone_hiding_the_website_is_a_warning() {
        let o = looked(vec![
            pair(
                "example.com",
                at(&["10.0.0.10", "10.0.0.11"], true),
                at(&["203.0.113.25"], false),
            ),
            pair(
                "www.example.com",
                at(&[], true),
                at(&["203.0.113.25"], false),
            ),
            pair(
                "mail.example.com",
                at(&["10.0.0.20"], true),
                at(&["203.0.113.30"], false),
            ),
            pair("autodiscover.example.com", at(&[], true), at(&[], false)),
        ]);
        let dcs = [ip("10.0.0.10"), ip("10.0.0.11")];
        let r = judge(&o, &dcs).unwrap();
        assert_eq!(r.status, Status::Warn);
        for want in [
            "holds its own copy of example.com: split DNS",
            "www is 203.0.113.25 on the internet, but this network's DNS says it doesn't exist",
            "example.com is the domain controllers inside (10.0.0.10, 10.0.0.11)",
            "Split: mail is 10.0.0.20 inside, 203.0.113.30 outside",
        ] {
            assert!(r.detail.contains(want), "{want}: {}", r.detail);
        }
        assert!(
            !r.detail.contains("autodiscover"),
            "exists nowhere: {}",
            r.detail
        );
    }

    #[test]
    fn deliberate_split_dns_is_shown_not_judged() {
        let o = looked(vec![
            pair(
                "example.com",
                at(&["203.0.113.25"], true),
                at(&["203.0.113.25"], false),
            ),
            pair(
                "mail.example.com",
                at(&["192.168.1.10"], true),
                at(&["203.0.113.30"], false),
            ),
            pair("www.example.com", at(&["10.1.1.1"], true), at(&[], false)),
        ]);
        let r = judge(&o, &[]).unwrap();
        assert_eq!(r.status, Status::Ok, "{}", r.detail);
        assert!(
            r.detail
                .contains("Split: mail is 192.168.1.10 inside, 203.0.113.30 outside"),
            "{}",
            r.detail
        );
        assert!(r.detail.contains("www exists only inside"), "{}", r.detail);
        assert!(
            r.detail.contains("The same inside and out: example.com."),
            "{}",
            r.detail
        );
    }

    #[test]
    fn an_old_record_inside_warns_but_a_forwarders_difference_doesnt() {
        let old = looked(vec![pair(
            "www.example.com",
            at(&["198.51.100.7"], true),
            at(&["203.0.113.25"], false),
        )]);
        let r = judge(&old, &[]).unwrap();
        assert_eq!(r.status, Status::Warn);
        assert!(r.detail.contains("an old record inside"), "{}", r.detail);
        let cdn = looked(vec![pair(
            "www.example.com",
            at(&["198.51.100.7"], false),
            at(&["203.0.113.25"], false),
        )]);
        let r = judge(&cdn, &[]).unwrap();
        assert_eq!(r.status, Status::Ok);
        assert!(r.detail.contains("forwards example.com"), "{}", r.detail);
        assert!(r.detail.contains("a CDN or a cache"), "{}", r.detail);
    }

    #[test]
    fn nothing_to_compare_says_why() {
        assert_eq!(judge(&Outcome::NoZone, &[]), None);
        let r = judge(&Outcome::PublicInside("8.8.8.8".parse().unwrap()), &[]).unwrap();
        assert_eq!(r.status, Status::Unknown);
        assert!(r.detail.contains("8.8.8.8"));
        let redirected = looked(vec![pair(
            "example.com",
            at(&["10.0.0.10"], true),
            at(&["10.0.0.10"], true),
        )]);
        let r = judge(&redirected, &[]).unwrap();
        assert_eq!(r.status, Status::Unknown);
        assert!(r.detail.contains("redirects outbound DNS"), "{}", r.detail);
        let r = judge(&Outcome::NoPublic("none answered".into()), &[]).unwrap();
        assert_eq!(r.status, Status::Unknown);
        let o = looked(vec![pair(
            "www.example.com",
            Err("no answer".into()),
            at(&["203.0.113.25"], false),
        )]);
        let r = judge(&o, &[]).unwrap();
        assert_eq!(r.status, Status::Ok);
        assert!(
            r.detail
                .contains("Not compared: www: this network's DNS gave no answer"),
            "{}",
            r.detail
        );
    }

    /// Against the real network: `IS_ALIVE_DOMAIN=example.com cargo test --
    /// --ignored live_split_dns --nocapture`
    #[test]
    #[ignore = "needs the network"]
    fn live_split_dns() {
        let d = std::env::var("IS_ALIVE_DOMAIN").unwrap_or_default();
        let o = look(&[d], &dnsq::system_servers(), Duration::from_secs(2));
        println!("{o:#?}");
        println!("{:#?}", judge(&o, &[]));
    }
}
