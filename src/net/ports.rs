//! Port list parsing, presets and well-known service names.

pub const PRESETS: &[(&str, &str)] = &[
    (
        "Common",
        "21-23,25,53,80,110,135,139,143,389,443,445,465,587,636,993,995,1433,1723,3306,3389,5432,5900,5985,8080,8443",
    ),
    (
        "Windows / AD",
        "53,88,135,139,389,445,464,636,3268,3269,3389,5985,5986,9389",
    ),
    ("Web", "80,443,8000,8008,8080,8443,8888"),
    // The SSL-VPN portals over TCP; IKE, OpenVPN and WireGuard over UDP,
    // each probed in its own protocol (net/udp.rs).
    (
        "Firewall / VPN",
        "22,443,1723,4433,8443,10443,U:500,U:4500,U:1194,U:51820",
    ),
    ("Mail", "25,110,143,465,587,993,995"),
    ("Well-known 1-1024", "1-1024"),
];

/// Checked on live hosts by Subnet Sweep's "Mgmt ports" (Smart or All): the
/// management ports of switches, APs and firewalls, plus a few that mark a
/// host's role (SMB/RDP for Windows, 9100 printers, 554 cameras) and FTP,
/// which printers and NAS often leave on. A connect only: nothing is sent.
pub const INFRA: &[u16] = &[
    21, 22, 23, 80, 443, 445, 541, 554, 3389, 4433, 5000, 8080, 8291, 8443, 9100,
];

const SERVICES: &[(u16, &str)] = &[
    (20, "ftp-data"),
    (21, "ftp"),
    (22, "ssh"),
    (23, "telnet"),
    (25, "smtp"),
    (53, "dns"),
    (80, "http"),
    (88, "kerberos"),
    (110, "pop3"),
    (111, "rpcbind"),
    (135, "msrpc"),
    (139, "netbios-ssn"),
    (143, "imap"),
    (161, "snmp"),
    (389, "ldap"),
    (443, "https"),
    (445, "smb"),
    (464, "kpasswd"),
    (465, "smtps"),
    (500, "isakmp"),
    (514, "syslog"),
    (515, "lpd"),
    (541, "fortigate-fgfm"),
    (554, "rtsp"),
    (587, "submission"),
    (631, "ipp"),
    (636, "ldaps"),
    (853, "dns-over-tls"),
    (873, "rsync"),
    (993, "imaps"),
    (995, "pop3s"),
    (1194, "openvpn"),
    (1433, "mssql"),
    (1521, "oracle"),
    (1723, "pptp"),
    (1883, "mqtt"),
    (2049, "nfs"),
    (3268, "ldap-gc"),
    (3269, "ldaps-gc"),
    (3306, "mysql"),
    (3389, "rdp"),
    (4433, "sslvpn"),
    (4443, "https-alt"),
    (4500, "ipsec-nat-t"),
    (5000, "upnp-dsm"),
    (5001, "dsm-https"),
    (5060, "sip"),
    (5432, "postgres"),
    (5900, "vnc"),
    (5985, "winrm"),
    (5986, "winrm-https"),
    (6379, "redis"),
    (8000, "http-alt"),
    (8006, "proxmox"),
    (8008, "http-alt"),
    (8080, "http-proxy"),
    (8291, "winbox"),
    (8443, "https-alt"),
    (8888, "http-alt"),
    (9100, "jetdirect"),
    (9389, "ad-web-svc"),
    (9443, "https-alt"),
    (10443, "fortinet-sslvpn"),
    (25565, "minecraft"),
    (27017, "mongodb"),
    (51820, "wireguard"),
];

/// Whether a port's service speaks TLS from its first byte, for the Ports
/// tab's certificate read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tls {
    /// HTTPS, LDAPS, IMAPS, SSL-VPN portals and the like: read, and a
    /// failure is shown.
    Yes,
    /// A known service that doesn't (SSH, HTTP, SMB, RDP...), or only after
    /// a STARTTLS: not tried.
    No,
    /// Not a known port: tried, and shown only if it answers in TLS.
    Maybe,
}

/// Ports whose service is TLS from the start: the HTTPS family, the
/// implicit-TLS mail and directory ports, SSL-VPN portals and the web
/// admin pages of common appliances (Synology 5001, Proxmox 8006).
const TLS_PORTS: &[u16] = &[
    443, 465, 636, 853, 993, 995, 3269, 4433, 4443, 5001, 5986, 8006, 8443, 9443, 10443,
];

pub fn tls(port: u16) -> Tls {
    if TLS_PORTS.contains(&port) {
        Tls::Yes
    } else if service_name(port).is_empty() {
        Tls::Maybe
    } else {
        Tls::No
    }
}

pub fn service_name(port: u16) -> &'static str {
    SERVICES
        .binary_search_by_key(&port, |(p, _)| *p)
        .map(|i| SERVICES[i].1)
        .unwrap_or("")
}

/// Which protocol a port is checked over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Proto {
    Tcp,
    Udp,
}

/// Parse Port Check's box: "22,80,443,8000-8010,U:500,U:1194" into a
/// sorted, de-duplicated list. `U:` before a port or range makes it UDP
/// (nmap's spelling; `T:` is TCP, the default), for that item only.
/// Sorted by port, TCP before UDP on the same number.
pub fn parse_spec(spec: &str) -> Result<Vec<(u16, Proto)>, String> {
    let mut out = Vec::new();
    for part in spec
        .split([',', ' ', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let (proto, rest) = match part.split_once(':') {
            Some((p, r)) if p.eq_ignore_ascii_case("u") => (Proto::Udp, r),
            Some((p, r)) if p.eq_ignore_ascii_case("t") => (Proto::Tcp, r),
            Some(_) => return Err(format!("invalid port '{part}' (U: for UDP, T: for TCP)")),
            None => (Proto::Tcp, part),
        };
        out.extend(parse_ports(rest)?.into_iter().map(|p| (p, proto)));
    }
    out.sort_unstable();
    out.dedup();
    if out.is_empty() {
        return Err("no ports given".into());
    }
    Ok(out)
}

/// A port as Port Check writes it: "443", or "500/udp".
pub fn label(port: u16, proto: Proto) -> String {
    match proto {
        Proto::Tcp => port.to_string(),
        Proto::Udp => format!("{port}/udp"),
    }
}

/// Parse "22,80,443,8000-8010" into a sorted, de-duplicated port list.
pub fn parse_ports(spec: &str) -> Result<Vec<u16>, String> {
    let mut out = Vec::new();
    for part in spec
        .split([',', ' ', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let parse = |s: &str| {
            s.trim()
                .parse::<u16>()
                .ok()
                .filter(|&p| p != 0)
                .ok_or_else(|| format!("invalid port '{s}'"))
        };
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (parse(a)?, parse(b)?);
                if a > b {
                    return Err(format!("invalid range '{part}'"));
                }
                out.extend(a..=b);
            }
            None => out.push(parse(part)?),
        }
    }
    out.sort_unstable();
    out.dedup();
    if out.is_empty() {
        return Err("no ports given".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lists_and_ranges() {
        assert_eq!(
            parse_ports("443, 22,80-82,22").unwrap(),
            vec![22, 80, 81, 82, 443]
        );
        assert!(parse_ports("0").is_err());
        assert!(parse_ports("90-80").is_err());
        assert!(parse_ports("abc").is_err());
        assert_eq!(parse_ports("1-65535").unwrap().len(), 65535);
    }

    #[test]
    fn services_sorted_and_found() {
        assert!(SERVICES.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(service_name(3389), "rdp");
        assert_eq!(service_name(12345), "");
        assert!(INFRA.windows(2).all(|w| w[0] < w[1]));
        assert!(INFRA.iter().all(|&p| !service_name(p).is_empty()));
    }

    #[test]
    fn which_ports_are_read_for_a_certificate() {
        assert_eq!(tls(443), Tls::Yes);
        assert_eq!(tls(4433), Tls::Yes);
        assert_eq!(tls(5001), Tls::Yes);
        // Known and not TLS: SSH, HTTP, SMB, RDP, and SMTP (STARTTLS).
        for p in [22, 80, 445, 3389, 25, 587] {
            assert_eq!(tls(p), Tls::No, "{p}");
        }
        assert_eq!(tls(7443), Tls::Maybe);
        // Every TLS port has a name in the list, so the table shows it.
        for p in TLS_PORTS {
            assert!(!service_name(*p).is_empty(), "{p}");
        }
    }

    #[test]
    fn presets_parse() {
        for (_, spec) in PRESETS {
            parse_spec(spec).unwrap();
        }
        // The Map's and Full scan's quick check: TCP only.
        parse_ports(PRESETS[0].1).unwrap();
    }

    #[test]
    fn u_makes_a_port_udp() {
        use Proto::*;
        assert_eq!(
            parse_spec("443,u:500, U:4500-4501,T:22,500").unwrap(),
            vec![
                (22, Tcp),
                (443, Tcp),
                (500, Tcp),
                (500, Udp),
                (4500, Udp),
                (4501, Udp)
            ]
        );
        assert!(parse_spec("X:22").is_err());
        assert!(parse_spec("U:").is_err());
        assert!(parse_spec("U:0").is_err());
        assert_eq!(label(500, Udp), "500/udp");
        assert_eq!(label(443, Tcp), "443");
    }
}
