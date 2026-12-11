//! Registration lookup using the IANA WHOIS directory and registry referral.
use crate::input::Field;
use crate::job::{Job, pump};
use crate::widgets::{self, Action};
use eframe::egui::{self, RichText};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// What a lookup found: the server that answered, the text to show, copy
/// and save, and, when the registry IANA pointed to didn't answer, why.
#[derive(Debug, PartialEq)]
struct Record {
    server: String,
    text: String,
    note: Option<String>,
}

#[derive(Default)]
pub struct Whois {
    /// The name the last lookup asked about, as read from the box then.
    ran: String,
    found: Option<Record>,
    error: Option<String>,
    /// Stop was pressed before an answer came.
    stopped: bool,
    job: Option<Job<Result<Record, String>>>,
}

impl Whois {
    /// The WHOIS view, laid out like every run-bar tab. `query` is the box
    /// it shares with DNS records: a name typed in one is there in the other.
    pub fn ui(&mut self, ui: &mut egui::Ui, query: &mut String) {
        let running = pump(&mut self.job, |r| match r {
            Ok(rec) => self.found = Some(rec),
            Err(e) => self.error = Some(e),
        });
        let mut enter = false;
        ui.horizontal_wrapped(|ui| {
            enter |= widgets::field(
                ui,
                "Name or IP",
                Field::Name,
                query,
                widgets::MAIN_W,
                "example.com or 8.8.8.8",
            );
            match widgets::run_button(ui, running, enter) {
                Action::Start => self.start(ui.ctx(), query),
                // The lookup ends by itself within its deadline; Stop lets
                // go of it now.
                Action::Stop => {
                    self.job = None;
                    self.stopped = true;
                }
                Action::None => {}
            }
        });
        widgets::toolbar_note(
            ui,
            "Registration records from IANA and the registry it points to. Some registries \
             limit WHOIS or hide contact details.",
        );
        widgets::error(ui, &self.error);
        if let Some(n) = self.found.as_ref().and_then(|f| f.note.as_deref()) {
            widgets::warning(ui, n);
        }
        ui.separator();
        widgets::status_row(
            ui,
            |ui| {
                if self.stopped {
                    ui.weak("Stopped");
                } else if let Some(f) = &self.found {
                    ui.label(RichText::new(&self.ran).strong());
                    ui.separator();
                    ui.label(format!("answered by {}", f.server));
                }
            },
            |ui| {
                let text = self.found.as_ref().map(|f| f.text.clone());
                ui.add_enabled_ui(text.is_some(), |ui| {
                    widgets::save_button(ui, "whois", || text.clone().unwrap_or_default());
                    widgets::copy_button(ui, || text.clone().unwrap_or_default());
                });
            },
        );
        let Some(found) = &self.found else {
            // After a run the error or "Stopped" above says what happened.
            if !running && self.error.is_none() && !self.stopped {
                widgets::empty_state(
                    ui,
                    "Look up a registration",
                    "Enter a domain or IP and press Enter: who registered it, with which \
                     registrar, when it expires and its name servers, or which network an \
                     address belongs to. Needs outbound TCP port 43.",
                    &[],
                );
            }
            return;
        };
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&found.text).monospace()).selectable(true));
            });
    }

    fn start(&mut self, ctx: &egui::Context, query: &str) {
        self.error = None;
        self.stopped = false;
        match crate::input::dns_name(query) {
            Ok(q) => {
                self.found = None;
                self.ran = q.clone();
                self.job = Some(Job::spawn(ctx, move |tx| tx.send(lookup(&q))));
            }
            Err(e) => self.error = Some(e),
        }
    }
}
/// Longest one server may take, from connecting to its last byte: a server
/// that sends a byte every few seconds can't hold a lookup for hours.
const WHOLE: Duration = Duration::from_secs(20);

fn query(server: &str, name: &str) -> Result<String, String> {
    let timeout = Duration::from_secs(8);
    let deadline = std::time::Instant::now() + WHOLE;
    let addresses = (server, 43)
        .to_socket_addrs()
        .map_err(|e| format!("couldn't look up {server}: {e}"))?;
    let mut stream = addresses
        .take(4)
        .find_map(|a| TcpStream::connect_timeout(&a, timeout).ok())
        .ok_or_else(|| format!("Cannot reach {server}:43. WHOIS needs outbound TCP port 43."))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(format!("{name}\r\n").as_bytes())
        .map_err(|e| e.to_string())?;
    let bytes = read_reply(&mut stream, deadline, timeout).map_err(|e| format!("{server}: {e}"))?;
    if bytes.len() > 262144 {
        return Err("WHOIS response exceeds 256 KiB".into());
    }
    if bytes.is_empty() {
        return Err("WHOIS server returned no records".into());
    }
    // What a server sends is shown, copied and saved: no control or bidi
    // characters to rearrange or hide what's on screen.
    Ok(crate::net::sanitize_text(&String::from_utf8_lossy(&bytes)))
}
/// Read to the end, past 256 KiB, or until `deadline`: each read waits at
/// most `each`, and never past the deadline.
fn read_reply(
    stream: &mut TcpStream,
    deadline: std::time::Instant,
    each: Duration,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err("took too long to answer".into());
        }
        stream
            .set_read_timeout(Some(left.min(each)))
            .map_err(|e| e.to_string())?;
        match stream.read(&mut chunk) {
            Ok(0) => return Ok(bytes),
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(e.to_string()),
        }
        if bytes.len() > 262144 {
            return Ok(bytes);
        }
    }
}

fn referral(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        let host = value.trim();
        ((key.eq_ignore_ascii_case("refer") || key.eq_ignore_ascii_case("whois"))
            && host.contains('.')
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
        .then_some(host)
    })
}
const IANA: &str = "whois.iana.org";

fn lookup(name: &str) -> Result<Record, String> {
    let directory = query(IANA, name)?;
    Ok(match referral(&directory) {
        Some(server) => match query(server, name) {
            Ok(record) => Record {
                server: server.into(),
                text: format!("Query: {name}\nServer: {server}\n\n{record}"),
                note: None,
            },
            Err(e) => Record {
                server: IANA.into(),
                text: format!(
                    "IANA directory response\n\n{directory}\nRegistry lookup failed: {e}"
                ),
                note: Some(format!(
                    "{server} didn't answer, so this is IANA's directory entry only: {e}"
                )),
            },
        },
        None => Record {
            server: IANA.into(),
            text: format!("Server: {IANA}\n\n{directory}"),
            note: None,
        },
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    /// A directory's reply, damaged any way, gives a referral or None.
    #[test]
    fn damaged_replies_never_panic() {
        crate::hostile::each_text(
            "domain: COM\nrefer: whois.verisign-grs.com\nstatus: ACTIVE\n",
            |t| {
                let _ = referral(t);
            },
        );
    }

    /// A server that sends a byte every so often is given up on at the
    /// deadline, not after hours; what it sends loses its control and
    /// bidi characters but keeps its lines.
    #[test]
    fn a_dripping_server_is_cut_off() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                for _ in 0..100 {
                    if s.write_all(b"x").is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        let mut s = TcpStream::connect(addr).unwrap();
        let t = std::time::Instant::now();
        let r = read_reply(
            &mut s,
            std::time::Instant::now() + Duration::from_millis(600),
            Duration::from_millis(300),
        );
        assert!(r.is_err() && t.elapsed() < Duration::from_secs(3), "{r:?}");
        assert_eq!(
            crate::net::sanitize_text("Domain: a.com\r\n\u{202E}evil\u{7}\tok\n"),
            "Domain: a.com\nevil\tok\n"
        );
    }
    #[test]
    fn directory_referrals() {
        assert_eq!(
            referral("refer: whois.verisign-grs.com\n"),
            Some("whois.verisign-grs.com")
        );
        assert_eq!(referral("whois: example.com:43"), None);
        assert_eq!(referral("refer: localhost"), None);
    }
}
