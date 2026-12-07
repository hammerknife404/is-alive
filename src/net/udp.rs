//! UDP probes for Port Check: whether a VPN endpoint answers, from where a
//! client would connect. A TCP connect can't test UDP, and an empty
//! datagram gets nothing back from a VPN, so each VPN port gets the first
//! packet of its own protocol, the one a real client sends first:
//!
//! - **IKE** (500, and 4500 behind its four-byte non-ESP marker): one
//!   IKEv2 IKE_SA_INIT offering common ciphers. Any IKE reply that echoes
//!   our SPI proves a responder: an SA_INIT back, or a notify saying why not
//!   (no proposal in common, another DH group, a cookie first). Never
//!   IKEv1, and never aggressive mode, which hands out a hash of the
//!   pre-shared key. The responder holds a half-open SA until its own
//!   timeout; its log shows a negotiation from this computer that went no
//!   further.
//! - **OpenVPN** (1194): P_CONTROL_HARD_RESET_CLIENT_V2, unsigned. A server
//!   without tls-auth or tls-crypt answers with its own reset; one with
//!   them drops anything unsigned, by design, so silence isn't "closed".
//! - **WireGuard** (51820): it never answers without a valid key, so there
//!   is nothing to send but a byte; only "closed" can come back.
//! - Anything else: an empty datagram.
//!
//! On every port an ICMP port unreachable is "closed": the host said
//! nothing listens. Silence is "no answer", open or filtered: UDP can't
//! tell them apart without the service's own reply. Each probe is sent
//! twice before it counts as silent (firewalls rate-limit ICMP, and UDP
//! loses packets).

use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

/// Tries before a port counts as silent.
const TRIES: usize = 2;

/// What a UDP port gave back.
#[derive(Clone, Debug, PartialEq)]
pub enum UdpState {
    /// It answered; what the answer says.
    Open(String),
    /// ICMP port unreachable: nothing listens there.
    Closed,
    /// Nothing came back, every try.
    Silent,
    /// The probe itself failed (no route, an unreachable host).
    Error(String),
}

/// The protocol a port's probe speaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ike,
    /// IKE on 4500, behind the non-ESP marker.
    IkeNatT,
    OpenVpn,
    WireGuard,
    Other,
}

impl Kind {
    pub fn of(port: u16) -> Self {
        match port {
            500 => Kind::Ike,
            4500 => Kind::IkeNatT,
            1194 => Kind::OpenVpn,
            51820 => Kind::WireGuard,
            _ => Kind::Other,
        }
    }

    /// A VPN's port: its silence says something, so Port Check shows it
    /// even with closed and filtered hidden.
    pub fn is_vpn(self) -> bool {
        self != Kind::Other
    }
}

/// What silence means on a port, in a line.
pub fn silence(port: u16) -> &'static str {
    match Kind::of(port) {
        Kind::Ike => {
            "No IKE responder, or a firewall drops it. An IKEv1-only VPN may also ignore an \
             IKEv2 probe"
        }
        Kind::IkeNatT => {
            "No answer. Some VPNs only answer on 4500 once a negotiation on 500 has found NAT: \
             check 500 too"
        }
        Kind::OpenVpn => {
            "No answer. OpenVPN with tls-auth or tls-crypt ignores anything unsigned, by \
             design, so this can be a working server; a port nothing listens on reads closed"
        }
        Kind::WireGuard => {
            "WireGuard never answers without a valid key, by design: whether it's up can't be \
             told from outside. A port nothing listens on reads closed"
        }
        Kind::Other => "Open or filtered: UDP can't tell them apart without the service's reply",
    }
}

/// Probe one UDP port: its protocol's first packet, up to twice, each
/// waiting `timeout`. Returns the state and the reply time.
pub fn probe(addr: SocketAddr, timeout: Duration) -> (UdpState, f64) {
    match exchange(addr, timeout) {
        Ok(r) => r,
        Err(e) => (UdpState::Error(e.to_string()), 0.0),
    }
}

fn exchange(addr: SocketAddr, timeout: Duration) -> io::Result<(UdpState, f64)> {
    let local: SocketAddr = if addr.is_ipv4() {
        "0.0.0.0:0".parse().expect("an address")
    } else {
        "[::]:0".parse().expect("an address")
    };
    let sock = UdpSocket::bind(local)?;
    // Connected: the system then reports an ICMP port unreachable for it
    // as a refused (Linux) or reset (Windows) receive.
    sock.connect(addr)?;
    sock.set_read_timeout(Some(timeout))?;
    let kind = Kind::of(addr.port());
    let id: [u8; 8] = random_bytes();
    let packet = match kind {
        Kind::Ike => ike_sa_init(id),
        Kind::IkeNatT => [&[0u8; 4][..], &ike_sa_init(id)].concat(),
        Kind::OpenVpn => openvpn_reset(id),
        // Anything: it's dropped unless it's a valid handshake.
        Kind::WireGuard => vec![0],
        Kind::Other => Vec::new(),
    };
    let mut buf = [0u8; 2048];
    for _ in 0..TRIES {
        let t0 = Instant::now();
        sock.send(&packet)?;
        loop {
            match sock.recv(&mut buf) {
                Ok(n) => {
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    if let Some(said) = read(kind, &buf[..n], id) {
                        return Ok((UdpState::Open(said), ms));
                    }
                    // Not a reply to this probe (a stray, or a late answer
                    // to the first try): keep listening this try out.
                    if t0.elapsed() >= timeout {
                        break;
                    }
                }
                Err(e) => match e.kind() {
                    io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset => {
                        return Ok((UdpState::Closed, t0.elapsed().as_secs_f64() * 1000.0));
                    }
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => break,
                    io::ErrorKind::HostUnreachable | io::ErrorKind::NetworkUnreachable => {
                        return Ok((UdpState::Error(e.to_string()), 0.0));
                    }
                    _ => return Err(e),
                },
            }
        }
    }
    Ok((UdpState::Silent, 0.0))
}

/// What a reply on a `kind` port says, if it answers this probe (`id`).
pub fn read(kind: Kind, reply: &[u8], id: [u8; 8]) -> Option<String> {
    match kind {
        Kind::Ike => read_ike(reply, id),
        Kind::IkeNatT => reply
            .strip_prefix(&[0u8; 4][..])
            .and_then(|r| read_ike(r, id)),
        Kind::OpenVpn => read_openvpn(reply, id),
        Kind::WireGuard => Some(format!(
            "Answered ({} bytes), which WireGuard never does: something else listens here",
            reply.len()
        )),
        Kind::Other => Some(format!(
            "Answered ({} byte{})",
            reply.len(),
            if reply.len() == 1 { "" } else { "s" }
        )),
    }
}

/// A few random bytes for an SPI, a session ID or a nonce: unique, not
/// secret (nothing is ever keyed from them).
fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < N {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        for b in h.finish().to_le_bytes() {
            if i < N {
                out[i] = b;
                i += 1;
            }
        }
    }
    out
}

// ---------------------------------------------------------------- IKEv2

const SA: u8 = 33;
const KE: u8 = 34;
const NONCE: u8 = 40;
const NOTIFY: u8 = 41;
const IKE_SA_INIT: u8 = 34;
/// The DH group the probe's KE payload is for: 2048-bit MODP, which every
/// IKEv2 implementation has.
const PROBE_GROUP: u16 = 14;

/// The transforms the probe offers, in one proposal: (type, id, key
/// length). AES-CBC and HMAC-SHA2 or SHA-1, groups 14, 19 and 2: what
/// most firewalls accept, so an answer usually says which it picked.
const OFFER: &[(u8, u16, Option<u16>)] = &[
    (1, 12, Some(256)), // ENCR_AES_CBC 256
    (1, 12, Some(128)), // ENCR_AES_CBC 128
    (2, 5, None),       // PRF_HMAC_SHA2_256
    (2, 2, None),       // PRF_HMAC_SHA1
    (3, 12, None),      // AUTH_HMAC_SHA2_256_128
    (3, 2, None),       // AUTH_HMAC_SHA1_96
    (4, PROBE_GROUP, None),
    (4, 19, None), // ECP 256
    (4, 2, None),  // MODP 1024
];

/// A payload: its generic header (next payload, not critical, length) and
/// its body.
fn payload(next: u8, body: &[u8]) -> Vec<u8> {
    let mut p = vec![next, 0];
    p.extend_from_slice(&((body.len() + 4) as u16).to_be_bytes());
    p.extend_from_slice(body);
    p
}

/// An IKEv2 IKE_SA_INIT request (RFC 7296): header, SA, KE, Ni.
pub fn ike_sa_init(spi: [u8; 8]) -> Vec<u8> {
    // The proposal's transforms.
    let mut transforms = Vec::new();
    for (i, (kind, id, key)) in OFFER.iter().enumerate() {
        let last = i + 1 == OFFER.len();
        let attr: Vec<u8> = key.map_or(Vec::new(), |k| {
            // Key Length, TV format.
            [0x80, 0x0E, (k >> 8) as u8, k as u8].to_vec()
        });
        let len = 8 + attr.len() as u16;
        transforms.push(if last { 0 } else { 3 });
        transforms.push(0);
        transforms.extend_from_slice(&len.to_be_bytes());
        transforms.push(*kind);
        transforms.push(0);
        transforms.extend_from_slice(&id.to_be_bytes());
        transforms.extend_from_slice(&attr);
    }
    // One proposal: number 1, protocol IKE, no SPI.
    let mut proposal = vec![0, 0];
    proposal.extend_from_slice(&((8 + transforms.len()) as u16).to_be_bytes());
    proposal.extend_from_slice(&[1, 1, 0, OFFER.len() as u8]);
    proposal.extend_from_slice(&transforms);
    // KE: the group, then a public value. Random bytes stand in for one:
    // the exchange never goes far enough for a key to come of it.
    let mut ke = PROBE_GROUP.to_be_bytes().to_vec();
    ke.extend_from_slice(&[0, 0]);
    let public: [u8; 256] = random_bytes();
    ke.extend_from_slice(&public);
    let nonce: [u8; 32] = random_bytes();
    let body = [
        payload(KE, &proposal),
        payload(NONCE, &ke),
        payload(0, &nonce),
    ]
    .concat();
    let mut m = spi.to_vec();
    m.extend_from_slice(&[0; 8]);
    // Next payload SA, version 2.0, IKE_SA_INIT, the initiator flag,
    // message ID 0.
    m.extend_from_slice(&[SA, 0x20, IKE_SA_INIT, 0x08, 0, 0, 0, 0]);
    m.extend_from_slice(&((28 + body.len()) as u32).to_be_bytes());
    m.extend_from_slice(&body);
    m
}

/// What an IKE reply to the probe with SPI `spi` says; None for anything
/// else.
pub fn read_ike(r: &[u8], spi: [u8; 8]) -> Option<String> {
    if r.len() < 28 || r[..8] != spi {
        return None;
    }
    match r[17] >> 4 {
        2 => {}
        1 => {
            return Some(
                "IKE answers, but only IKEv1: it refused the IKEv2 probe. IKEv1 is legacy \
                 (and aggressive mode with a pre-shared key can be cracked offline)"
                    .into(),
            );
        }
        _ => return None,
    }
    let len = (u32::from_be_bytes(r[24..28].try_into().ok()?) as usize).min(r.len());
    let mut next = r[16];
    let mut at = 28;
    let mut chosen = None;
    let mut notify = None;
    while next != 0 && at + 4 <= len {
        let plen = u16::from_be_bytes([r[at + 2], r[at + 3]]) as usize;
        if plen < 4 || at + plen > len {
            break;
        }
        let body = &r[at + 4..at + plen];
        match next {
            SA => chosen = chosen.or_else(|| describe_sa(body)),
            NOTIFY if body.len() >= 4 => {
                let spi_len = body[1] as usize;
                let kind = u16::from_be_bytes([body[2], body[3]]);
                let data = body.get(4 + spi_len..).unwrap_or(&[]);
                // An error notify says more than a status one.
                if notify.is_none_or(|(k, _): (u16, &[u8])| k >= 16384 && kind < 16384) {
                    notify = Some((kind, data));
                }
            }
            _ => {}
        }
        next = r[at];
        at += plen;
    }
    let mut said = "IKEv2 VPN answers".to_string();
    match (notify, chosen) {
        (Some((17, d)), _) if d.len() >= 2 => {
            let g = u16::from_be_bytes([d[0], d[1]]);
            said += &format!(
                ": it wants DH group {g} ({}), not the probe's {PROBE_GROUP}",
                group_name(g)
            );
        }
        (Some((14, _)), _) => {
            said += ": none of the probe's common ciphers suit it (NO_PROPOSAL_CHOSEN), so it's \
                      set to others, stronger or older"
        }
        (Some((16390, _)), _) => said += ": it asked for a cookie first (DoS protection, or busy)",
        (Some((k, _)), None) if k < 16384 => said += &format!(" with error notify {k}"),
        (_, Some(c)) => said += &format!(": it accepted the probe's {c}"),
        _ => {}
    }
    Some(said)
}

/// "AES-CBC-256, HMAC-SHA2-256, DH group 14", from a chosen SA's one
/// proposal.
fn describe_sa(sa: &[u8]) -> Option<String> {
    if sa.len() < 8 {
        return None;
    }
    let plen = (u16::from_be_bytes([sa[2], sa[3]]) as usize).min(sa.len());
    let spi_len = sa[6] as usize;
    let mut at = 8 + spi_len;
    let mut parts: Vec<String> = Vec::new();
    while at + 8 <= plen {
        let tlen = u16::from_be_bytes([sa[at + 2], sa[at + 3]]) as usize;
        if tlen < 8 || at + tlen > plen {
            break;
        }
        let kind = sa[at + 4];
        let id = u16::from_be_bytes([sa[at + 6], sa[at + 7]]);
        let mut key = None;
        let mut a = at + 8;
        while a + 4 <= at + tlen {
            let t = u16::from_be_bytes([sa[a], sa[a + 1]]);
            if t == 0x800E {
                key = Some(u16::from_be_bytes([sa[a + 2], sa[a + 3]]));
            }
            a += if t & 0x8000 != 0 {
                4
            } else {
                4 + u16::from_be_bytes([sa[a + 2], sa[a + 3]]) as usize
            };
        }
        parts.push(match (kind, id) {
            (1, 12) => format!("AES-CBC-{}", key.unwrap_or(128)),
            (1, n) => format!("cipher {n}"),
            // The PRF isn't named: the integrity algorithm says the same.
            (2, _) => String::new(),
            (3, 12) => "HMAC-SHA2-256".into(),
            (3, 2) => "HMAC-SHA1".into(),
            (3, n) => format!("integrity {n}"),
            (4, g) => format!("DH group {g}"),
            _ => String::new(),
        });
        at += tlen;
    }
    parts.retain(|p| !p.is_empty());
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn group_name(g: u16) -> &'static str {
    match g {
        2 => "1024-bit MODP, weak",
        5 => "1536-bit MODP, weak",
        14 => "2048-bit MODP",
        15 => "3072-bit MODP",
        16 => "4096-bit MODP",
        19 => "256-bit ECP",
        20 => "384-bit ECP",
        21 => "521-bit ECP",
        31 => "Curve25519",
        _ => "a group the probe didn't offer",
    }
}

// --------------------------------------------------------------- OpenVPN

/// P_CONTROL_HARD_RESET_CLIENT_V2 (opcode 7, key 0) with session `id`, no
/// HMAC, no acks, packet ID 0: what a client without tls-auth sends first.
pub fn openvpn_reset(id: [u8; 8]) -> Vec<u8> {
    let mut p = vec![7 << 3];
    p.extend_from_slice(&id);
    p.extend_from_slice(&[0, 0, 0, 0, 0]);
    p
}

/// A P_CONTROL_HARD_RESET_SERVER_V2 (opcode 8), acknowledging `id` where
/// the reply carries the session it answers.
pub fn read_openvpn(r: &[u8], id: [u8; 8]) -> Option<String> {
    if r.len() < 14 || r[0] >> 3 != 8 {
        return None;
    }
    let acks = r[9] as usize;
    let remote = r.get(10 + 4 * acks..18 + 4 * acks);
    // Cut short before the session it acknowledges: not a whole reply.
    if acks > 0 && remote != Some(&id[..]) {
        return None;
    }
    Some(
        "OpenVPN answers, to anyone: without tls-auth or tls-crypt its TLS handshake is open to \
         every scan (tls-crypt would make it silent to them)"
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_short_and_random_replies_never_panic() {
        let spi = [7u8; 8];
        // The probe's own SA payload, as a reply's chosen one.
        let probe = ike_sa_init(spi);
        let plen = u16::from_be_bytes([probe[30], probe[31]]) as usize;
        let offer = probe[32..28 + plen].to_vec();
        let whole = [
            ike_reply(spi, 0x20, &[notify(17, &[0, 19])]),
            ike_reply(spi, 0x20, &[(SA, offer)]),
            ike_reply(spi, 0x20, &[notify(16388, &[0; 20]), notify(14, &[])]),
        ];
        for m in &whole {
            for n in 0..=m.len() {
                let _ = read_ike(&m[..n], spi);
                let natt = [&[0u8; 4][..], &m[..n]].concat();
                let _ = read(Kind::IkeNatT, &natt, spi);
            }
        }
        // Random bytes, some with the probe's own SPI in front so the
        // payload walk runs over them.
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut byte = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        };
        for i in 0..4000 {
            let mut m: Vec<u8> = (0..i % 300).map(|_| byte()).collect();
            if i % 2 == 0 && m.len() >= 28 {
                m[..8].copy_from_slice(&spi);
                m[17] = 0x20;
            }
            for kind in [Kind::Ike, Kind::OpenVpn, Kind::WireGuard, Kind::Other] {
                let _ = read(kind, &m, spi);
            }
        }
        // An OpenVPN reset cut short of the session it acknowledges isn't
        // taken as an answer.
        let mut reset = vec![8 << 3];
        reset.extend_from_slice(&[1; 8]);
        reset.extend_from_slice(&[1, 0, 0, 0, 0]);
        assert!(read_openvpn(&reset, spi).is_none());
        reset.extend_from_slice(&spi);
        assert!(read_openvpn(&reset, spi).is_some());
    }

    /// An IKE reply to `spi`: the header, then `payloads` as (type, body).
    fn ike_reply(spi: [u8; 8], version: u8, payloads: &[(u8, Vec<u8>)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (i, (_, b)) in payloads.iter().enumerate() {
            let next = payloads.get(i + 1).map_or(0, |p| p.0);
            body.extend(payload(next, b));
        }
        let mut m = spi.to_vec();
        m.extend_from_slice(&[9; 8]);
        m.extend_from_slice(&[
            payloads.first().map_or(0, |p| p.0),
            version,
            IKE_SA_INIT,
            0x20,
            0,
            0,
            0,
            0,
        ]);
        m.extend_from_slice(&((28 + body.len()) as u32).to_be_bytes());
        m.extend(body);
        m
    }

    fn notify(kind: u16, data: &[u8]) -> (u8, Vec<u8>) {
        let mut b = vec![0, 0];
        b.extend_from_slice(&kind.to_be_bytes());
        b.extend_from_slice(data);
        (NOTIFY, b)
    }

    #[test]
    fn the_ike_probe_is_a_well_formed_sa_init() {
        let spi = [1, 2, 3, 4, 5, 6, 7, 8];
        let m = ike_sa_init(spi);
        assert_eq!(&m[..8], &spi);
        assert_eq!(&m[8..16], &[0; 8], "no responder SPI yet");
        assert_eq!(&m[16..20], &[SA, 0x20, IKE_SA_INIT, 0x08]);
        assert_eq!(
            u32::from_be_bytes(m[24..28].try_into().unwrap()) as usize,
            m.len()
        );
        // SA, KE, Ni chained, each length right, ending at the end.
        let (mut next, mut at, mut seen) = (m[16], 28, Vec::new());
        while next != 0 {
            seen.push(next);
            let plen = u16::from_be_bytes([m[at + 2], m[at + 3]]) as usize;
            if next == KE {
                assert_eq!(u16::from_be_bytes([m[at + 4], m[at + 5]]), PROBE_GROUP);
                assert_eq!(plen, 8 + 256);
            }
            next = m[at];
            at += plen;
        }
        assert_eq!(seen, [SA, KE, NONCE]);
        assert_eq!(at, m.len());
        // The proposal names every transform, the last marked last.
        let sa = &m[28 + 4..];
        assert_eq!(sa[7] as usize, OFFER.len());
        // Its own reply describes it back.
        let chosen = describe_sa(&m[32..32 + u16::from_be_bytes([m[30], m[31]]) as usize - 4]);
        assert!(chosen.unwrap().starts_with("AES-CBC-256, AES-CBC-128"));
        // On 4500 the same, behind the non-ESP marker; random per probe.
        assert_ne!(ike_sa_init(spi)[28..], ike_sa_init(spi)[28..]);
    }

    #[test]
    fn ike_replies_say_why() {
        let spi = [7; 8];
        let r = |p: &[(u8, Vec<u8>)]| read_ike(&ike_reply(spi, 0x20, p), spi).unwrap();
        // A chosen proposal: what it accepted.
        let sa = {
            let t = |kind: u8, id: u16, attr: &[u8], last| {
                let mut v = vec![if last { 0 } else { 3 }, 0];
                v.extend_from_slice(&(8 + attr.len() as u16).to_be_bytes());
                v.extend_from_slice(&[kind, 0]);
                v.extend_from_slice(&id.to_be_bytes());
                v.extend_from_slice(attr);
                v
            };
            let ts = [
                t(1, 12, &[0x80, 0x0E, 1, 0], false),
                t(2, 5, &[], false),
                t(3, 12, &[], false),
                t(4, 14, &[], true),
            ]
            .concat();
            let mut p = vec![0, 0];
            p.extend_from_slice(&((8 + ts.len()) as u16).to_be_bytes());
            p.extend_from_slice(&[1, 1, 0, 4]);
            p.extend(ts);
            (SA, p)
        };
        assert_eq!(
            r(&[sa]),
            "IKEv2 VPN answers: it accepted the probe's AES-CBC-256, HMAC-SHA2-256, DH group 14"
        );
        assert_eq!(
            r(&[notify(17, &[0, 19])]),
            "IKEv2 VPN answers: it wants DH group 19 (256-bit ECP), not the probe's 14"
        );
        assert!(r(&[notify(14, &[])]).contains("NO_PROPOSAL_CHOSEN"));
        assert!(r(&[notify(16390, &[1, 2, 3])]).contains("cookie"));
        // A status notify (NAT detection) beside the error: the error wins.
        assert!(r(&[notify(16388, &[0; 20]), notify(14, &[])]).contains("NO_PROPOSAL"));
        // IKEv1 only.
        let v1 = ike_reply(spi, 0x10, &[]);
        assert!(read_ike(&v1, spi).unwrap().contains("only IKEv1"));
        // Someone else's SPI, short or garbage: not an answer to this probe.
        assert!(read_ike(&ike_reply([8; 8], 0x20, &[]), spi).is_none());
        assert!(read_ike(&[0; 10], spi).is_none());
        // Lengths that lie never read past the reply.
        let mut bad = ike_reply(spi, 0x20, &[notify(14, &[])]);
        bad[30] = 0xFF;
        let _ = read_ike(&bad, spi);
        for n in 0..bad.len() {
            let _ = read_ike(&bad[..n], spi);
        }
        // On 4500, behind the marker.
        let nat = [&[0u8; 4][..], &ike_reply(spi, 0x20, &[notify(14, &[])])].concat();
        assert!(read(Kind::IkeNatT, &nat, spi).is_some());
        assert!(read(Kind::IkeNatT, &nat[4..], spi).is_none());
    }

    #[test]
    fn openvpn_answers_its_reset_with_its_own() {
        let id = [3; 8];
        let p = openvpn_reset(id);
        assert_eq!(p.len(), 14);
        assert_eq!(p[0], 0x38, "P_CONTROL_HARD_RESET_CLIENT_V2, key 0");
        assert_eq!(&p[1..9], &id);
        // The server's reset, acknowledging packet 0 of our session.
        let mut reply = vec![8 << 3];
        reply.extend_from_slice(&[5; 8]);
        reply.push(1);
        reply.extend_from_slice(&[0; 4]);
        reply.extend_from_slice(&id);
        reply.extend_from_slice(&[0; 4]);
        assert!(read_openvpn(&reply, id).unwrap().contains("tls-crypt"));
        // Acknowledging someone else's session, or another opcode: no.
        assert!(read_openvpn(&reply, [4; 8]).is_none());
        reply[0] = 9 << 3;
        assert!(read_openvpn(&reply, id).is_none());
        assert!(read_openvpn(&[0x40; 5], id).is_none());
    }

    #[test]
    fn every_vpn_port_says_what_its_silence_means() {
        for p in [500, 4500, 1194, 51820] {
            assert!(Kind::of(p).is_vpn());
            assert_ne!(silence(p), silence(9));
        }
        assert!(!Kind::of(53).is_vpn());
        assert!(silence(51820).contains("can't be told from outside"));
        assert_eq!(
            read(Kind::Other, &[1], [0; 8]).unwrap(),
            "Answered (1 byte)"
        );
        assert!(
            read(Kind::WireGuard, &[1, 2], [0; 8])
                .unwrap()
                .contains("something else")
        );
    }

    /// A port on this computer with nothing on it: an ICMP port unreachable
    /// comes back from the loopback, so it reads closed, not silent.
    #[test]
    fn nothing_listening_reads_closed() {
        let free = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = free.local_addr().unwrap();
        drop(free);
        let (state, _) = probe(addr, Duration::from_millis(500));
        assert_eq!(state, UdpState::Closed);
        // And something that answers anything reads open.
        let echo = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = echo.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut b = [0u8; 64];
            if let Ok((_, from)) = echo.recv_from(&mut b) {
                let _ = echo.send_to(b"hi", from);
            }
        });
        let (state, _) = probe(addr, Duration::from_millis(1000));
        assert_eq!(state, UdpState::Open("Answered (2 bytes)".into()));
        t.join().unwrap();
    }
}
