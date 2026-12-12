//! NTP as a client asks it: one SNTP request (RFC 4330), and what the
//! server's reply says about the server's own clock as well as the offset.
//! Every answer carries the server's stratum, its leap indicator and a
//! reference ID: the upstream server's IPv4 address (stratum 2 and up) or a
//! reference clock's code (stratum 1). `LOCL` there is a server running on
//! its own clock, a domain controller on "Local CMOS Clock" among them.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Seconds from 1900 (NTP's epoch) to 1970.
pub const NTP_EPOCH: f64 = 2_208_988_800.0;

/// Tries before a server counts as silent: UDP loses packets.
const TRIES: usize = 2;

/// Seconds since 1970 now.
pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// An NTP timestamp (bytes 0..8: seconds since 1900, then the fraction)
/// as seconds since 1970. The seconds wrap on 7 Feb 2036: a value from
/// the first half of the range is read as the next era (2036 on), since
/// nothing this computer asks about is from before 1968.
pub fn time(b: &[u8]) -> f64 {
    let mut s = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64;
    if s < 2_147_483_648.0 {
        s += 4_294_967_296.0;
    }
    let f = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as f64 / 4_294_967_296.0;
    s + f - NTP_EPOCH
}

/// A server's answer to one request.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// Leap indicator: 3 is "not synchronized".
    pub leap: u8,
    /// 1 a reference clock, 2 and up that many hops from one; 0 is a "kiss
    /// of death" (the refid then says why), 16 unsynchronized.
    pub stratum: u8,
    pub refid: [u8; 4],
    /// This computer's clock minus the server's, in seconds (positive when
    /// this computer is ahead); None when the server sent no time.
    pub offset: Option<f64>,
}

/// What a reply says of the server's own clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Health {
    /// Synchronized to something: its time is worth comparing.
    Synced,
    /// It runs on its own clock (refid LOCL): Windows' "Local CMOS Clock",
    /// or ntpd's and chrony's local clock. Its time drifts with nothing to
    /// correct it.
    OwnClock,
    /// It says it isn't synchronized (leap indicator 3, stratum 16, or
    /// stratum 0 without a kiss code): clients may refuse its time.
    Unsynced,
    /// A kiss of death: it refused this computer (DENY, RSTR, RATE).
    Refused(String),
}

impl Reply {
    pub fn health(&self) -> Health {
        if self.stratum == 0 {
            return match self.kiss() {
                Some(k) if matches!(k.as_str(), "DENY" | "RSTR" | "RATE") => Health::Refused(k),
                _ => Health::Unsynced,
            };
        }
        if self.leap == 3 || self.stratum >= 16 {
            Health::Unsynced
        } else if &self.refid == b"LOCL" {
            Health::OwnClock
        } else {
            Health::Synced
        }
    }

    /// A kiss code: four capital letters in the refid of a stratum 0 reply.
    fn kiss(&self) -> Option<String> {
        self.refid
            .iter()
            .all(u8::is_ascii_uppercase)
            .then(|| String::from_utf8_lossy(&self.refid).into_owned())
    }

    /// Where it says it gets its time: the upstream server's IPv4 address
    /// (stratum 2 and up), or a reference clock's code at stratum 1 ("GPS",
    /// "PPS", "LOCL"). None when there's nothing readable: an IPv6
    /// upstream's refid is a hash, not an address.
    pub fn upstream(&self) -> Option<Upstream> {
        match self.stratum {
            1 => {
                let code: String = self
                    .refid
                    .iter()
                    .take_while(|&&b| b != 0)
                    .map(|&b| b as char)
                    .collect();
                (!code.is_empty() && code.chars().all(|c| c.is_ascii_graphic()))
                    .then_some(Upstream::Clock(code))
            }
            2..=15 => {
                let ip = Ipv4Addr::from(self.refid);
                (!ip.is_unspecified() && !ip.is_broadcast()).then_some(Upstream::Server(ip))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upstream {
    Server(Ipv4Addr),
    Clock(String),
}

/// Read a reply to a request carrying `origin` in its transmit timestamp,
/// sent at `t1` and read at `t4` (seconds since 1970). A reply that doesn't
/// echo `origin` isn't an answer to this request, and one that isn't a
/// server's (mode 4) isn't an answer at all.
pub fn parse(reply: &[u8], origin: &[u8; 8], t1: f64, t4: f64) -> Option<Reply> {
    if reply.len() < 48 || reply[0] & 0x07 != 4 || reply[24..32] != origin[..] {
        return None;
    }
    let sent = &reply[40..48];
    let offset = (sent != [0; 8]).then(|| {
        let t2 = time(&reply[32..40]);
        let t3 = time(sent);
        // Theirs minus ours, so negative when ours is ahead: flip it.
        -(((t2 - t1) + (t3 - t4)) / 2.0)
    });
    Some(Reply {
        leap: reply[0] >> 6,
        stratum: reply[1],
        refid: [reply[12], reply[13], reply[14], reply[15]],
        offset,
    })
}

/// Ask one server: one packet each way, sent again once if nothing comes
/// back within `timeout`.
pub fn query(addr: SocketAddr, timeout: Duration) -> io::Result<Reply> {
    let bind = match addr.ip() {
        IpAddr::V4(_) => "0.0.0.0:0",
        IpAddr::V6(_) => "[::]:0",
    };
    let sock = UdpSocket::bind(bind)?;
    // Connected: datagrams from anywhere else are dropped by the system.
    sock.connect(addr)?;
    sock.set_read_timeout(Some(timeout))?;
    let mut last = io::Error::new(io::ErrorKind::TimedOut, "no answer");
    for _ in 0..TRIES {
        let mut req = [0u8; 48];
        req[0] = 0x23; // version 4, client
        // A transmit timestamp no one else can guess, echoed back by the
        // server as its originate timestamp (RFC 4330 §5).
        let origin = {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(now().to_bits());
            h.finish().to_be_bytes()
        };
        req[40..48].copy_from_slice(&origin);
        let t1 = now();
        sock.send(&req)?;
        let mut buf = [0u8; 68];
        match sock.recv(&mut buf) {
            Ok(n) => {
                let t4 = now();
                return parse(&buf[..n], &origin, t1, t4)
                    .ok_or_else(|| io::Error::other("not an NTP server's answer"));
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                last = io::Error::new(io::ErrorKind::TimedOut, "no answer");
            }
            // An ICMP port unreachable: nothing listens there.
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An NTP timestamp for `t` (seconds since 1970).
    pub fn ts(t: f64) -> Vec<u8> {
        let n = t + NTP_EPOCH;
        let s = n.trunc() as u64 as u32;
        let f = (n.fract() * 4_294_967_296.0) as u32;
        let mut b = s.to_be_bytes().to_vec();
        b.extend(f.to_be_bytes());
        b
    }

    /// A server's reply to `origin`, its clock `ahead` seconds ahead of
    /// ours at `t1`.
    pub fn reply(origin: &[u8; 8], t1: f64, ahead: f64, stratum: u8, refid: &[u8; 4]) -> Vec<u8> {
        let mut r = vec![0u8; 48];
        r[0] = 0x24; // version 4, server
        r[1] = stratum;
        r[12..16].copy_from_slice(refid);
        r[24..32].copy_from_slice(origin);
        r[32..40].copy_from_slice(&ts(t1 + 0.05 + ahead));
        r[40..48].copy_from_slice(&ts(t1 + 0.05 + ahead));
        r
    }

    const T1: f64 = 1_800_000_000.0;
    const O: [u8; 8] = [7, 1, 2, 3, 4, 5, 6, 8];

    #[test]
    fn a_reply_says_how_the_server_keeps_time() {
        let r = parse(&reply(&O, T1, 2.0, 3, &[10, 0, 0, 10]), &O, T1, T1 + 0.1).unwrap();
        assert!(
            (r.offset.unwrap() + 2.0).abs() < 0.01,
            "this computer is 2 s slow"
        );
        assert_eq!(r.health(), Health::Synced);
        assert_eq!(
            r.upstream(),
            Some(Upstream::Server(Ipv4Addr::new(10, 0, 0, 10)))
        );
        // A DC on "Local CMOS Clock": stratum 1, LOCL.
        let r = parse(&reply(&O, T1, -400.0, 1, b"LOCL"), &O, T1, T1 + 0.1).unwrap();
        assert_eq!(r.health(), Health::OwnClock);
        assert_eq!(r.upstream(), Some(Upstream::Clock("LOCL".into())));
        assert!(r.offset.unwrap() > 399.0, "this computer is ahead of it");
        // A GPS clock is a real reference.
        let r = parse(&reply(&O, T1, 0.0, 1, b"GPS\0"), &O, T1, T1).unwrap();
        assert_eq!(r.health(), Health::Synced);
        assert_eq!(r.upstream(), Some(Upstream::Clock("GPS".into())));
    }

    #[test]
    fn unsynchronized_and_refusing_servers_say_so() {
        let mut r = reply(&O, T1, 0.0, 3, &[10, 0, 0, 10]);
        r[0] |= 0xC0; // leap indicator 3
        assert_eq!(parse(&r, &O, T1, T1).unwrap().health(), Health::Unsynced);
        // Windows Time before it has synced: stratum 0, no kiss code.
        let r = reply(&O, T1, 0.0, 0, &[0; 4]);
        assert_eq!(parse(&r, &O, T1, T1).unwrap().health(), Health::Unsynced);
        let r = reply(&O, T1, 0.0, 16, &[0; 4]);
        assert_eq!(parse(&r, &O, T1, T1).unwrap().health(), Health::Unsynced);
        let r = reply(&O, T1, 0.0, 0, b"RATE");
        assert_eq!(
            parse(&r, &O, T1, T1).unwrap().health(),
            Health::Refused("RATE".into())
        );
        // No time sent: no offset to make up.
        let mut r = reply(&O, T1, 0.0, 0, b"INIT");
        r[32..48].fill(0);
        let p = parse(&r, &O, T1, T1).unwrap();
        assert_eq!((p.health(), p.offset), (Health::Unsynced, None));
    }

    #[test]
    fn only_this_requests_answer_counts() {
        let r = reply(&O, T1, 0.0, 2, &[192, 0, 2, 1]);
        assert_eq!(parse(&r, &[0; 8], T1, T1), None, "someone else's answer");
        assert_eq!(parse(&r[..20], &O, T1, T1), None);
        let mut client = r.clone();
        client[0] = 0x23;
        assert_eq!(parse(&client, &O, T1, T1), None, "not a server's");
    }

    /// A whole exchange over a socket: a DC on its own clock, 400 s behind,
    /// that only answers the second try.
    #[test]
    fn a_query_reads_a_real_exchange_and_tries_twice() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut buf = [0u8; 48];
            let _ = server.recv_from(&mut buf).unwrap(); // the first is lost
            let (_, from) = server.recv_from(&mut buf).unwrap();
            let origin: [u8; 8] = buf[40..48].try_into().unwrap();
            let r = reply(&origin, now(), -400.0, 1, b"LOCL");
            server.send_to(&r, from).unwrap();
        });
        let r = query(addr, Duration::from_millis(300)).unwrap();
        t.join().unwrap();
        assert_eq!(r.health(), Health::OwnClock);
        let off = r.offset.unwrap();
        assert!(
            (off - 400.0).abs() < 1.0,
            "{off}: this computer is 400 s ahead"
        );
        // Nothing listening: no hang, an error.
        let gone = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = gone.local_addr().unwrap();
        drop(gone);
        assert!(query(addr, Duration::from_millis(200)).is_err());
    }

    #[test]
    fn hostile_ntp_replies_never_panic() {
        let good = reply(&O, T1, 2.0, 1, b"LOCL");
        crate::hostile::each(&good, |r| {
            if let Some(p) = parse(r, &O, T1, T1 + 0.1) {
                let _ = (p.health(), p.upstream());
            }
        });
    }

    /// Past 7 Feb 2036 NTP's seconds wrap to 0: read as the next era, not
    /// 136 years back.
    #[test]
    fn ntp_time_after_2036() {
        // 2040-01-01 00:00:00 UTC, as NTP sends it (seconds wrapped).
        let unix = 2_208_988_800.0_f64;
        let ntp_secs = ((unix + NTP_EPOCH) as u64 % (1u64 << 32)) as u32;
        let mut b = ntp_secs.to_be_bytes().to_vec();
        b.extend([0; 4]);
        assert_eq!(time(&b), unix);
        // And today's stays today's.
        let now = 1_800_000_000.0_f64;
        let mut b = ((now + NTP_EPOCH) as u32).to_be_bytes().to_vec();
        b.extend([0; 4]);
        assert_eq!(time(&b), now);
    }
}
