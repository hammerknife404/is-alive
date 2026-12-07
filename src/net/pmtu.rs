//! Path MTU: pings with Don't Fragment set, a binary search for the
//! largest packet that gets through. Full scan measures it to the internet
//! (1.1.1.1, between 1400 and 1500 bytes); Ping's MTU mode to any IPv4
//! host, down to 1280 bytes, for a VPN tunnel's own MTU. A router that can't pass a packet should answer
//! "fragmentation needed" (path MTU discovery works); one that drops it
//! silently is a black hole, and TCP connections that send full-size
//! packets stall through it.

use super::checks::{Item, Status};
use super::icmp::{self, EchoStatus};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

pub const TARGET: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
/// The search's bounds, as whole IP packets: Ethernet's 1500 down to below
/// common VPN and tunnel sizes (`LOW`, the internet's), or to IPv6's
/// minimum link MTU (`TUNNEL_LOW`, Ping's MTU mode): a tunnel inside a
/// tunnel, or AnyConnect's 1300, sits under 1400, and a path under 1280
/// is broken for IPv6 whatever it is.
pub const HIGH: u16 = 1500;
pub const LOW: u16 = 1400;
pub const TUNNEL_LOW: u16 = 1280;

/// Where a measurement goes and how far down its search looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub target: Ipv4Addr,
    pub low: u16,
}

/// Full scan's: 1.1.1.1, from 1400 bytes up.
pub const INTERNET: Path = Path {
    target: TARGET,
    low: LOW,
};

impl Path {
    /// Ping's MTU mode: any host, from 1280 bytes up.
    pub fn to(target: Ipv4Addr) -> Self {
        Self {
            target,
            low: TUNNEL_LOW,
        }
    }
}
/// IPv4 (20) and ICMP (8) headers: the payload is the size less these.
const HEADERS: u16 = 28;
/// IPv4 (20) and TCP (20) headers: TCP's MSS is the MTU less these.
const TCP_HEADERS: u16 = 40;
/// A packet every path passes: 84 bytes, like a plain ping.
pub const BASELINE: u16 = 84;
/// 1.1.1.1 rate-limits ICMP: a size is lost only after this many tries.
const TRIES: usize = 3;
const WAIT_MS: u32 = 1000;
const GAP: Duration = Duration::from_millis(250);
/// A probe given up on because the run was stopped.
const STOPPED: &str = "stopped";

/// What one size got.
#[derive(Clone, Debug, PartialEq)]
pub enum Probe {
    Through,
    /// "Fragmentation needed": from a router (`from`), or this computer's
    /// own link (`from` None); with the MTU it named.
    TooBig {
        mtu: Option<u16>,
        from: Option<IpAddr>,
    },
    /// No answer at all, every try.
    Lost,
    Error(String),
}

/// One size, tried up to `tries` times by `send` (silence is tried again;
/// any answer is final). Gives up between tries once `stop` says so.
pub fn try_size(
    mut send: impl FnMut() -> icmp::EchoResult,
    tries: usize,
    stop: &dyn Fn() -> bool,
) -> Probe {
    let mut last_err = None;
    for i in 0..tries {
        if stop() {
            return Probe::Error(STOPPED.into());
        }
        if i > 0 {
            std::thread::sleep(GAP);
        }
        let r = send();
        if r.is_reply() {
            return Probe::Through;
        }
        if r.too_big() {
            return Probe::TooBig {
                mtu: r.mtu,
                from: r.from,
            };
        }
        match r.status {
            EchoStatus::Timeout => {}
            EchoStatus::Unreachable(m) | EchoStatus::Error(m) => last_err = Some(m),
            EchoStatus::TtlExpired => last_err = Some("TTL expired in transit".into()),
            EchoStatus::Reply => return Probe::Through,
        }
    }
    last_err.map_or(Probe::Lost, Probe::Error)
}

/// The sizes tried, in order: `HIGH` first (most paths pass it, and that
/// settles it), then `low`, then halving the gap between the largest size
/// that passed and the smallest that didn't, until they're one apart.
/// `probe` is one size with its retries, so a size only counts as failed
/// once every try is spent: one lost reply can't steer the search. Nothing
/// more is tried once `stop` says so.
pub fn search(
    low: u16,
    mut probe: impl FnMut(u16) -> Probe,
    stop: &dyn Fn() -> bool,
) -> Vec<(u16, Probe)> {
    let mut tried = Vec::new();
    // Whether `size` passed; None once stopped.
    let mut go = |size: u16, tried: &mut Vec<(u16, Probe)>| {
        if stop() {
            return None;
        }
        let p = probe(size);
        let through = p == Probe::Through;
        let stopped = matches!(&p, Probe::Error(e) if e == STOPPED);
        tried.push((size, p));
        (!stopped).then_some(through)
    };
    if go(HIGH, &mut tried) != Some(false) || go(low, &mut tried) != Some(true) {
        return tried;
    }
    let (mut lo, mut hi) = (low, HIGH);
    let mut rechecked = false;
    loop {
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            match go(mid, &mut tried) {
                Some(true) => lo = mid,
                Some(false) => hi = mid,
                None => return tried,
            }
        }
        // The size just above the largest that passed, silent every try:
        // look once more before it names a black hole at that exact size
        // (1.1.1.1's rate limit, a traceroute running at the same time).
        let silent = tried
            .iter()
            .rev()
            .find(|(s, _)| *s == hi)
            .is_some_and(|(_, p)| *p == Probe::Lost);
        if rechecked || !silent {
            return tried;
        }
        rechecked = true;
        match go(hi, &mut tried) {
            Some(true) => {
                lo = hi;
                // The smallest size above that has failed (HIGH always has).
                hi = tried
                    .iter()
                    .filter(|(s, p)| *s > lo && *p != Probe::Through)
                    .map(|(s, _)| *s)
                    .min()
                    .unwrap_or(lo);
                if hi <= lo {
                    return tried;
                }
            }
            _ => return tried,
        }
    }
}

/// Probe the baseline, then search for the largest size that passes;
/// nothing more is sent once `stop` says so (a dropped or replaced run).
/// `each` sees every echo as it comes back, with its size (Ping's MTU mode
/// lists them).
pub fn measure(
    path: Path,
    stop: &dyn Fn() -> bool,
    each: &mut dyn FnMut(u16, &icmp::EchoResult),
) -> (Probe, Vec<(u16, Probe)>) {
    let each = std::cell::RefCell::new(each);
    let send = |size: u16| {
        let each = &each;
        move || {
            let r = icmp::echo_df(path.target, WAIT_MS, size - HEADERS);
            (each.borrow_mut())(size, &r);
            r
        }
    };
    let base = try_size(send(BASELINE), TRIES, stop);
    if base != Probe::Through {
        return (base, Vec::new());
    }
    let sizes = search(path.low, |s| try_size(send(s), TRIES, stop), stop);
    (base, sizes)
}

/// The largest size that passed, if one did.
pub fn largest(sizes: &[(u16, Probe)]) -> Option<u16> {
    sizes
        .iter()
        .filter(|(_, p)| *p == Probe::Through)
        .map(|(s, _)| *s)
        .max()
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The verdict. `vpn`: the VPN adapter the route to the target goes
/// through.
pub fn judge(path: Path, base: &Probe, sizes: &[(u16, Probe)], vpn: Option<&str>) -> Item {
    let check = "Path MTU";
    let Path { target, low } = path;
    let via = vpn
        .map(|v| {
            format!(
                " The route to {target} goes through a VPN adapter ({v}): its tunnel adds \
                 headers, so a path MTU under 1500 is expected."
            )
        })
        .unwrap_or_default();
    match base {
        Probe::Through => {}
        Probe::Error(e) => {
            return Item {
                check,
                status: Status::Unknown,
                detail: format!("Couldn't ping {target} to measure it: {e}.{via}"),
            };
        }
        _ => {
            return Item {
                check,
                status: Status::Unknown,
                detail: format!(
                    "{target} didn't answer even a small ping, so the path MTU couldn't be \
                     measured (ICMP blocked, or no internet).{via}"
                ),
            };
        }
    }
    let largest = largest(sizes);
    let above = |n: u16| sizes.iter().filter(move |(s, _)| *s > n);
    let floor = largest.unwrap_or(BASELINE);
    if largest == Some(HIGH) {
        return Item {
            check,
            status: Status::Ok,
            detail: format!(
                "Full-size 1500-byte packets reach {target} unfragmented: nothing on the way \
                 lowers the MTU.{via}"
            ),
        };
    }
    // What came back for the sizes that didn't pass.
    let told = above(floor).find_map(|(s, p)| match p {
        Probe::TooBig { mtu, from } => Some((*s, *mtu, *from)),
        _ => None,
    });
    let mut silent: Vec<u16> = above(floor)
        .filter(|(_, p)| *p == Probe::Lost)
        .map(|(s, _)| *s)
        .collect();
    silent.sort_unstable();
    silent.dedup();
    let errors: Vec<String> = above(floor)
        .filter_map(|(s, p)| match p {
            Probe::Error(e) => Some(format!("{s}: {e}")),
            _ => None,
        })
        .collect();
    // Exact when the size one byte up was tried and didn't pass.
    let passes = match largest {
        Some(n) if above(n).any(|(s, _)| *s == n + 1) => {
            format!(
                "{n} bytes is the largest packet that passes ({} doesn't)",
                n + 1
            )
        }
        Some(n) => format!("{n}-byte packets pass"),
        None => format!("nothing from {low} bytes up passed (the small {BASELINE}-byte ping did)"),
    };
    // Where silence starts, and what to set: MSS is the MTU less the IPv4
    // and TCP headers (40 bytes).
    let (silence, set) = match largest {
        Some(n) => (
            format!("Silence above {n} bytes"),
            format!("lower the MTU to {n} (TCP MSS {})", n - TCP_HEADERS),
        ),
        None => (
            format!("Silence from {low} bytes up"),
            format!(
                "lower the MTU below {low} (TCP MSS below {})",
                low - TCP_HEADERS
            ),
        ),
    };
    if let Some((size, mtu, from)) = told {
        let named = mtu.map(|m| format!(", MTU {m}")).unwrap_or_default();
        // What happened at that size, and what drops the silent ones.
        let (answered, beyond) = match from {
            Some(ip) => (
                format!(
                    "at {size} bytes \"fragmentation needed\" came back ({ip} answered{named})"
                ),
                "A hop past it drops them without saying so: an MTU black hole further along.",
            ),
            // Its own link's MTU (a VPN adapter's, often), or one a router
            // reported on an earlier run (the system keeps it for a while).
            None => (
                format!(
                    "at {size} bytes this computer wouldn't send it (too big for its own adapter, \
                     or for a path MTU it had already learned{named})"
                ),
                "Something past this computer drops them without saying so: an MTU black hole \
                 (through a VPN, usually the tunnel itself, its adapter's MTU set higher than \
                 the tunnel carries).",
            ),
        };
        // Silent at a size the reported MTU allows (or, with none named,
        // smaller than the size that got the answer): a hop past that
        // router drops it without saying so. Discovery only half works.
        // Through a VPN this is the usual one: this computer refuses what's
        // over the tunnel adapter's MTU, and the tunnel loses what's under.
        let hidden: Vec<u16> = silent
            .iter()
            .copied()
            .filter(|&s| mtu.map_or(s < size, |m| s <= m))
            .collect();
        let within = if mtu.is_some() {
            "within that MTU"
        } else {
            "smaller than that"
        };
        if !hidden.is_empty() {
            return Item {
                check,
                status: Status::Warn,
                detail: format!(
                    "{silence}: {passes}; {answered}, but {hidden:?}-byte packets, {within}, \
                     vanish with no answer after {TRIES} tries each. {beyond} Connections that \
                     send full-size packets can stall: {set} on the router or tunnel, or clamp \
                     TCP MSS there.{via}"
                ),
            };
        }
        let extra = if silent.is_empty() {
            String::new()
        } else {
            format!(" Some sizes got no answer at all ({silent:?}), likely rate limiting.")
        };
        return Item {
            check,
            status: Status::Ok,
            detail: format!(
                "Path MTU found: {passes}; {answered}, so path MTU discovery works and \
                 connections adjust on their own.{extra}{via}"
            ),
        };
    }
    if !silent.is_empty() {
        return Item {
            check,
            status: Status::Warn,
            detail: format!(
                "{silence}: {passes}, but {silent:?}-byte packets vanish with no \
                 \"fragmentation needed\" coming back, after {TRIES} tries each. That's an MTU \
                 black hole: connections that send full-size packets can stall (pages that \
                 half-load, VPNs, file copies). {} on the router or tunnel (or clamp TCP MSS \
                 there), or let ICMP \"fragmentation needed\" through the firewall.{via}",
                capitalise(&set)
            ),
        };
    }
    Item {
        check,
        status: Status::Unknown,
        detail: format!("{passes}; larger sizes failed: {}.{via}", errors.join("; ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::icmp::EchoResult;

    fn res(status: EchoStatus, mtu: Option<u16>) -> EchoResult {
        EchoResult {
            from: Some("192.0.2.1".parse().unwrap()),
            rtt_ms: 1.0,
            ttl: None,
            status,
            mtu,
        }
    }

    #[test]
    fn a_rate_limited_size_is_tried_again_before_its_lost() {
        let mut n = 0;
        let p = try_size(
            || {
                n += 1;
                if n < 3 {
                    res(EchoStatus::Timeout, None)
                } else {
                    res(EchoStatus::Reply, None)
                }
            },
            3,
            &|| false,
        );
        assert_eq!(p, Probe::Through);
        assert_eq!(n, 3);
        assert_eq!(
            try_size(|| res(EchoStatus::Timeout, None), 2, &|| false),
            Probe::Lost
        );
        // Stopped: nothing is sent.
        let mut sent = 0;
        let p = try_size(
            || {
                sent += 1;
                res(EchoStatus::Timeout, None)
            },
            3,
            &|| true,
        );
        assert!(matches!(p, Probe::Error(_)) && sent == 0);
        let big = try_size(
            || res(EchoStatus::Error("packet too big".into()), Some(1492)),
            3,
            &|| false,
        );
        assert_eq!(
            big,
            Probe::TooBig {
                mtu: Some(1492),
                from: Some("192.0.2.1".parse().unwrap())
            }
        );
    }

    #[test]
    fn fragmentation_needed_is_healthy_and_silence_is_a_black_hole() {
        let too_big = |m| Probe::TooBig {
            mtu: Some(m),
            from: Some("192.0.2.1".parse().unwrap()),
        };
        // Everything through.
        let all = vec![(HIGH, Probe::Through)];
        assert_eq!(
            judge(INTERNET, &Probe::Through, &all, None).status,
            Status::Ok
        );
        // PPPoE: 1500 told to shrink, 1492 passes.
        let pppoe = vec![
            (1500, too_big(1492)),
            (1492, Probe::Through),
            (1472, Probe::Through),
            (1400, Probe::Through),
        ];
        let r = judge(INTERNET, &Probe::Through, &pppoe, None);
        assert_eq!(r.status, Status::Ok);
        assert!(
            r.detail.contains("Path MTU found") && r.detail.contains("MTU 1492"),
            "{}",
            r.detail
        );
        // Black hole: nothing comes back above 1472.
        let hole = vec![
            (1500, Probe::Lost),
            (1492, Probe::Lost),
            (1472, Probe::Through),
            (1400, Probe::Through),
        ];
        let r = judge(INTERNET, &Probe::Through, &hole, None);
        assert_eq!(r.status, Status::Warn);
        assert!(
            r.detail.contains("Silence above 1472") && r.detail.contains("black hole"),
            "{}",
            r.detail
        );
        // Told to shrink to 1492, yet 1492 itself vanishes: a hop past the
        // router that answered is a black hole. Not "found".
        let half = vec![
            (1500, too_big(1492)),
            (1492, Probe::Lost),
            (1472, Probe::Through),
            (1400, Probe::Through),
        ];
        let r = judge(INTERNET, &Probe::Through, &half, None);
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(r.detail.contains("Silence above 1472") && r.detail.contains("[1492]"));
        // Through a VPN: said, whatever the result.
        let r = judge(INTERNET, &Probe::Through, &pppoe, Some("wg0"));
        assert!(r.detail.contains("VPN adapter (wg0)"));
        // 1.1.1.1 silent even for a small ping: not a black hole, unmeasured.
        let r = judge(INTERNET, &Probe::Lost, &[], None);
        assert_eq!(r.status, Status::Unknown);
        assert!(!r.detail.contains("black hole"));
    }

    /// A path: what a size gets, given the router's MTU and where (if
    /// anywhere) packets start vanishing with no answer.
    fn path(router: Option<u16>, hole_above: Option<u16>) -> impl Fn(u16) -> Probe {
        move |size| {
            if router.is_some_and(|m| size > m) {
                Probe::TooBig {
                    mtu: router,
                    from: Some("192.0.2.1".parse().unwrap()),
                }
            } else if hole_above.is_some_and(|h| size > h) {
                Probe::Lost
            } else {
                Probe::Through
            }
        }
    }

    #[test]
    fn the_search_names_the_exact_largest_size() {
        // Ethernet all the way: one probe settles it.
        let t = search(LOW, path(None, None), &|| false);
        assert_eq!(t, vec![(1500, Probe::Through)]);
        // PPPoE, the router says so: exactly 1492, and found.
        let t = search(LOW, path(Some(1492), None), &|| false);
        assert!(t.len() <= 9, "{t:?}");
        let r = judge(INTERNET, &Probe::Through, &t, None);
        assert_eq!(r.status, Status::Ok, "{}", r.detail);
        assert!(
            r.detail
                .contains("1492 bytes is the largest packet that passes (1493 doesn't)")
                && r.detail.contains("Path MTU found"),
            "{}",
            r.detail
        );
        // An odd size, silent above it: exact, and a black hole.
        let t = search(LOW, path(None, Some(1437)), &|| false);
        let r = judge(INTERNET, &Probe::Through, &t, None);
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(
            r.detail.contains("Silence above 1437")
                && r.detail.contains("1437 bytes is the largest")
                && r.detail.contains("black hole"),
            "{}",
            r.detail
        );
        // The router reports 1492, but a hop past it drops anything over
        // 1472 without a word: a silent size within the reported MTU is
        // still a black hole, not "found".
        let t = search(LOW, path(Some(1492), Some(1472)), &|| false);
        let r = judge(INTERNET, &Probe::Through, &t, None);
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(r.detail.contains("Silence above 1472"), "{}", r.detail);
        // The advice names the MTU and the MSS that goes with it.
        let t = search(LOW, path(None, Some(1437)), &|| false);
        let d = judge(INTERNET, &Probe::Through, &t, None).detail;
        assert!(d.contains("ower the MTU to 1437 (TCP MSS 1397)"), "{d}");
        // Silent from 1400 up: no "MSS 84", the advice is below 1400.
        let t = search(LOW, path(None, Some(1300)), &|| false);
        let r = judge(INTERNET, &Probe::Through, &t, None);
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(
            r.detail.contains("Silence from 1400 bytes up")
                && r.detail
                    .contains("Lower the MTU below 1400 (TCP MSS below 1360)")
                && !r.detail.contains("MSS 84"),
            "{}",
            r.detail
        );
        // Under 1400: the search stops at its floor and says so.
        let t = search(LOW, path(Some(1380), None), &|| false);
        assert_eq!(t.len(), 2);
        let r = judge(INTERNET, &Probe::Through, &t, None);
        assert!(
            r.detail.contains("nothing from 1400 bytes up"),
            "{}",
            r.detail
        );
        // Stopped: nothing is tried.
        assert!(search(LOW, path(None, None), &|| true).is_empty());
    }

    #[test]
    fn a_size_silent_every_try_is_looked_at_once_more() {
        // 1493 goes unanswered on its first three tries only (traceroute
        // hitting 1.1.1.1 at the same time): the recheck finds it passes,
        // and the search carries on up to the router's 1496.
        let real = path(Some(1496), None);
        let mut misses = 3;
        let t = search(
            LOW,
            |size| {
                if size == 1493 && misses > 0 {
                    misses -= 3;
                    return Probe::Lost;
                }
                real(size)
            },
            &|| false,
        );
        let r = judge(INTERNET, &Probe::Through, &t, None);
        assert_eq!(r.status, Status::Ok, "{t:?} {}", r.detail);
        assert!(
            r.detail.contains("1496 bytes is the largest"),
            "{}",
            r.detail
        );
        // A real black hole stays one, the recheck said once.
        let t = search(LOW, path(None, Some(1437)), &|| false);
        assert_eq!(t.iter().filter(|(s, _)| *s == 1438).count(), 2, "{t:?}");
        let d = judge(INTERNET, &Probe::Through, &t, None).detail;
        assert!(d.contains("[1438,") || d.contains("[1438]"), "{d}");
    }

    #[test]
    fn through_a_tunnel_the_search_goes_down_to_1280() {
        let far = Path::to("10.20.0.5".parse().unwrap());
        // This computer refuses what's over the tunnel adapter's 1420 (no
        // router named: its own link), and the tunnel loses anything over
        // 1380 inside it, without a word: a black hole under the adapter's
        // MTU, named at its exact size.
        let tunnel = |size: u16| {
            if size > 1420 {
                Probe::TooBig {
                    mtu: Some(1420),
                    from: None,
                }
            } else if size > 1380 {
                Probe::Lost
            } else {
                Probe::Through
            }
        };
        let t = search(far.low, tunnel, &|| false);
        let r = judge(far, &Probe::Through, &t, Some("wg0"));
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(
            r.detail.contains("Silence above 1380")
                && r.detail.contains("1380 bytes is the largest")
                && r.detail
                    .contains("at 1500 bytes this computer wouldn't send it")
                && !r.detail.contains("came back (")
                && r.detail.contains("MTU 1420)")
                && r.detail.contains("ower the MTU to 1380 (TCP MSS 1340)")
                && r.detail
                    .contains("route to 10.20.0.5 goes through a VPN adapter (wg0)"),
            "{}",
            r.detail
        );
        // A healthy tunnel: refused over 1420, everything under it passes.
        let ok = |size: u16| {
            if size > 1420 {
                Probe::TooBig {
                    mtu: Some(1420),
                    from: None,
                }
            } else {
                Probe::Through
            }
        };
        let r = judge(far, &Probe::Through, &search(far.low, ok, &|| false), None);
        assert_eq!(r.status, Status::Ok, "{}", r.detail);
        assert!(
            r.detail.contains("1420 bytes is the largest"),
            "{}",
            r.detail
        );
        // AnyConnect's 1300: under the internet's 1400 floor, found here.
        let t = search(far.low, path(Some(1300), None), &|| false);
        let r = judge(far, &Probe::Through, &t, None);
        assert!(
            r.detail
                .contains("1300 bytes is the largest packet that passes (1301 doesn't)"),
            "{}",
            r.detail
        );
        // Under 1280: said against this floor, not the internet's.
        let t = search(far.low, path(None, Some(1200)), &|| false);
        let r = judge(far, &Probe::Through, &t, None);
        assert!(
            r.detail.contains("Silence from 1280 bytes up"),
            "{}",
            r.detail
        );
        // A router says "too big" without naming an MTU, and smaller sizes
        // vanish: still a black hole, not rate limiting.
        let unnamed = vec![
            (
                1500,
                Probe::TooBig {
                    mtu: None,
                    from: Some("192.0.2.1".parse().unwrap()),
                },
            ),
            (1280, Probe::Through),
            (1390, Probe::Through),
            (1445, Probe::Lost),
            (1417, Probe::Lost),
            (1403, Probe::Lost),
        ];
        let r = judge(far, &Probe::Through, &unnamed, None);
        assert_eq!(r.status, Status::Warn, "{}", r.detail);
        assert!(r.detail.contains("smaller than that"), "{}", r.detail);
    }

    #[test]
    fn one_lost_reply_doesnt_steer_the_search() {
        // 1.1.1.1 drops the first try of every size (rate limiting); with
        // the retries each size is still judged on what it really gets.
        let real = path(Some(1492), None);
        let mut seen = std::collections::HashMap::<u16, usize>::new();
        let t = search(
            LOW,
            |size| {
                try_size(
                    || {
                        let n = seen.entry(size).or_default();
                        *n += 1;
                        if *n == 1 {
                            return res(EchoStatus::Timeout, None);
                        }
                        match real(size) {
                            Probe::Through => res(EchoStatus::Reply, None),
                            _ => res(EchoStatus::Error("packet too big".into()), Some(1492)),
                        }
                    },
                    3,
                    &|| false,
                )
            },
            &|| false,
        );
        let largest = t
            .iter()
            .filter(|(_, p)| *p == Probe::Through)
            .map(|(s, _)| *s)
            .max();
        assert_eq!(largest, Some(1492), "{t:?}");
        assert!(!t.iter().any(|(_, p)| *p == Probe::Lost), "{t:?}");
    }
}
