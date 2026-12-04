//! Redaction for free text.
//!
//! The technician's own text (tech notes, known problems) is redacted only
//! where they say so: values picked by hand and the secret
//! values of the backups and exports loaded in Config Export
//! (`find_with` / `sanitize_with`). Nothing is guessed from patterns there.
//!
//! The pattern rules below (`find` / `sanitize`: credentials, keys, tokens,
//! personal and payment identifiers) are for text the app copies out of a
//! firewall config, such as rule comments, before it goes in a bundle.

use crate::re::Regex;
use std::ops::Range;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Kind {
    Key,
    Password,
    Token,
    Ssn,
    Card,
    Patient,
    Email,
    Phone,
    Address,
    /// Bank routing and account numbers.
    Account,
    /// Picked by the technician.
    Manual,
    /// A secret value from a loaded backup or export.
    Known,
}

impl Kind {
    fn plural(self) -> &'static str {
        match self {
            Kind::Key => "keys or certificates",
            Kind::Password => "passwords",
            Kind::Token => "tokens",
            Kind::Ssn => "SSNs",
            Kind::Card => "card numbers",
            Kind::Patient => "patient details",
            Kind::Email => "emails",
            Kind::Phone => "phone numbers",
            Kind::Address => "addresses",
            Kind::Account => "account numbers",
            Kind::Manual => "picked by hand",
            Kind::Known => "from the config",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Key => "key or certificate",
            Kind::Password => "password",
            Kind::Token => "token",
            Kind::Ssn => "SSN",
            Kind::Card => "card number",
            Kind::Patient => "patient detail",
            Kind::Email => "email",
            Kind::Phone => "phone",
            Kind::Address => "address",
            Kind::Account => "account number",
            Kind::Manual => "by hand",
            Kind::Known => "from config",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Byte range in the text.
    pub span: Range<usize>,
    pub kind: Kind,
}

struct Rule {
    kind: Kind,
    re: Regex,
    /// Capture group holding what to redact (0: the whole match).
    group: usize,
}

fn rule(kind: Kind, group: usize, re: &str) -> Rule {
    Rule {
        kind,
        re: crate::re::new(re),
        group,
    }
}

/// From a diagnosis label to the end of its line.
static DX_LINE: LazyLock<Regex> = LazyLock::new(|| {
    crate::re::new(r"(?im)\b(?:dx|diagnos[a-z]*|icd(?:-?10)?(?:\s+codes?)?)\b[^\n]*")
});
/// An ICD-10-CM code: letter, two characters, optional decimal part.
static ICD10: LazyLock<Regex> =
    LazyLock::new(|| crate::re::new(r"\b[A-TV-Z][0-9][0-9AB](?:\.[0-9A-TV-Z]{1,4})?\b"));

/// What `sanitize` leaves behind, `[🔑 REDACTED: …]` on one line; never
/// redacted again. Notes saved before the key was added hold the plain
/// `[REDACTED: …]` form. Found by hand, not by a pattern: Notes looks for
/// these every frame, through notes that hold megabytes of photos, and
/// regex-lite has no fast search for the `[` they start with.
fn marker_spans(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find('[').map(|i| from + i) {
        let rest = &text[at + 1..];
        let body = rest
            .strip_prefix("🔑 REDACTED: ")
            .or_else(|| rest.strip_prefix("REDACTED: "));
        // The marker ends at the first `]`, and never past the line.
        let end = body.and_then(|b| {
            let stop = b.find([']', '\n'])?;
            (b.as_bytes()[stop] == b']').then(|| text.len() - b.len() + stop + 1)
        });
        match end {
            Some(end) => {
                out.push(at..end);
                from = end;
            }
            None => from = at + 1,
        }
    }
    out
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    // A value: quoted, or a run of non-space characters.
    const V: &str = r#"("[^"\n]*"|'[^'\n]*'|\S+)"#;
    vec![
        rule(
            Kind::Key,
            0,
            r"(?s)-----BEGIN [A-Z0-9 ]+-----.*?(?:-----END [A-Z0-9 ]+-----|\z)",
        ),
        // Words that are only a secret when given a value: "key: …".
        // ("password hunter2" and friends are read by `password_values`.)
        rule(
            Kind::Password,
            2,
            &format!(
                r"(?im)\b(secret|api[ _-]?key|key|token|community|pin|credentials?|p)\s*(?:\bis\b|\bwas\b|[:=])\s*{V}"
            ),
        ),
        // user:password@host in a URL.
        rule(Kind::Password, 1, r"://[^\s:/@]+:([^\s@/]+)@"),
        // Well-known key shapes, then anything long and random-looking.
        rule(
            Kind::Token,
            0,
            r"\b(?:AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{20,}|xox[abpr]-[A-Za-z0-9-]{10,}|sk-[A-Za-z0-9_-]{20,})\b",
        ),
        rule(Kind::Token, 0, r"\b[A-Za-z0-9+/_-]{32,}={0,2}"),
        rule(Kind::Ssn, 0, r"\b\d{3}-\d{2}-\d{4}\b"),
        rule(Kind::Card, 0, r"\b(?:\d[ -]?){12,18}\d\b"),
        // The rest of a card: its security code and an expiry written mm/yy.
        rule(
            Kind::Card,
            1,
            r"(?i)\b(?:cvv2?|cvc2?|csc|security\s+code)\s*[:#=]?\s*(\d{3,4})\b",
        ),
        rule(
            Kind::Card,
            1,
            r"(?i)\b(?:exp(?:iry|iration|ires)?\.?(?:\s+date)?)\s*[:#=]?\s*((?:0?[1-9]|1[0-2])\s*/\s*(?:\d{2}|\d{4}))\b",
        ),
        // Bank details: a 9-digit routing number, an account number.
        rule(
            Kind::Account,
            1,
            r"(?i)\b(?:routing|aba|rtn)(?:\s*(?:no\.?|number|#))?\s*[:#=]?\s*(\d{9})\b",
        ),
        rule(
            Kind::Account,
            1,
            r"(?i)\b(?:acct|account)(?:\s*(?:no\.?|number|#))?\s*[:#=]?\s*(\d{6,17})\b",
        ),
        // A street address: number, name, street type, then city, state
        // and ZIP when they follow.
        rule(
            Kind::Address,
            0,
            r"\b\d{1,6}\s+(?:[NSEW]\.?\s+)?(?:[A-Z][a-z]+\s+){1,3}(?:St|Street|Ave|Avenue|Rd|Road|Ln|Lane|Dr|Drive|Blvd|Boulevard|Ct|Court|Way|Pl|Place|Hwy|Highway|Pkwy|Parkway|Cir|Circle|Ter|Terrace|Trl|Trail)\b\.?(?:,?\s+(?:Apt|Suite|Ste|Unit|#)\.?\s*[\w-]+)?(?:,\s*(?:[A-Z][a-z]+\s*){1,3})?(?:,?\s*[A-Z]{2})?(?:\s+\d{5}(?:-\d{4})?)?",
        ),
        // HIPAA identifiers: the rest of the line after the label.
        rule(
            Kind::Patient,
            2,
            r"(?im)\b(patient(?:'s)?(?:\s+name)?|pt\.?\s*name|member\s*id|insurance\s*id|subscriber\s*id)\s*[:#=]\s*([^\n]+)",
        ),
        rule(
            Kind::Patient,
            2,
            // With a separator any value; without one, only a number or
            // date, so prose ("not a date of birth or card") stays.
            r"(?im)\b(mrn|medical\s+record(?:\s+(?:no\.?|number|#))?|dob|d\.o\.b\.|date\s+of\s+birth|birth\s*date|ssn|social\s+security(?:\s+(?:no\.?|number|#))?)\b(?:\s*[:#=]\s*|\s+-\s+)([^\n]+)",
        ),
        rule(
            Kind::Patient,
            2,
            r"(?im)\b(mrn|medical\s+record(?:\s+(?:no\.?|number|#))?|dob|d\.o\.b\.|date\s+of\s+birth|birth\s*date|ssn|social\s+security(?:\s+(?:no\.?|number|#))?)\b\s+(\d[^\n]*)",
        ),
        rule(
            Kind::Email,
            0,
            r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b",
        ),
        rule(
            Kind::Phone,
            0,
            r"(?:\+?1[ .-]?)?(?:\(\d{3}\)|\b\d{3})[ .-]?\d{3}[ .-]\d{4}\b",
        ),
    ]
});

/// Words that mean a password follows, however it's phrased.
static PASSWORD: LazyLock<Regex> = LazyLock::new(|| {
    crate::re::new(
        r"(?i)\b(?:wi-?fi[ -]?(?:key|pass(?:word)?)|wpa2?[ -]?key|pre-?shared[ -]?key|pass(?:word|wd|phrase|code)?|pwd|pw|psk)\b",
    )
});

/// Between "password" and its value: "her password **was** hunter2".
const LINKS: &[&str] = &["is", "was", "are", "were", ":", "=", "-", "->"];
/// Words to step over looking for the value.
const FILLER: &[&str] = &[
    "the",
    "a",
    "an",
    "her",
    "his",
    "my",
    "our",
    "their",
    "your",
    "its",
    "this",
    "that",
    "new",
    "old",
    "set",
    "changed",
    "reset",
    "updated",
    "rotated",
    "to",
    "for",
    "of",
    "on",
    "at",
    "as",
    "now",
    "still",
    "temp",
    "temporary",
    "default",
    "current",
    "same",
    "also",
    "just",
    "be",
    "been",
    "will",
];
/// Words that say the sentence is about passwords, not giving one.
const NOT_VALUE: &[&str] = &[
    "policy",
    "policies",
    "manager",
    "vault",
    "expired",
    "expires",
    "expiry",
    "expiration",
    "required",
    "requires",
    "requirement",
    "requirements",
    "complexity",
    "length",
    "rule",
    "rules",
    "done",
    "protected",
    "prompt",
    "field",
    "history",
    "hint",
    "recovery",
    "change",
    "changes",
    "works",
    "worked",
    "working",
    "fixed",
    "needed",
    "saved",
    "stored",
    "missing",
    "wrong",
    "incorrect",
    "invalid",
    "issue",
    "issues",
    "problem",
    "error",
    "less",
    "login",
    "sync",
];

/// Ordinary words: after "password" with no "is" or ":" they're the
/// sentence going on ("give it a password when prompted"), not a value.
const PLAIN: &[&str] = &[
    "when", "while", "if", "then", "and", "or", "but", "so", "because", "until", "before", "after",
    "once", "unless", "with", "without", "from", "into", "in", "by", "via", "per", "you", "we",
    "they", "he", "she", "it", "i", "me", "us", "them", "him", "someone", "user", "users",
    "anyone", "everyone", "nobody", "here", "there", "again", "below", "above", "later", "first",
    "too", "only", "every", "each", "all", "any", "some", "none", "no", "not", "yes", "which",
    "who", "what", "where", "why", "how", "should", "would", "could", "can", "must", "may",
    "might", "do", "does", "did", "has", "have", "had", "get", "gets", "got", "give", "gave",
    "given", "enter", "entered", "type", "typed", "use", "used", "using", "see", "sent", "send",
    "ask", "asked", "comes", "came", "pops", "shows", "shown", "box", "screen", "window", "dialog",
    "page", "box", "form", "please", "like", "unknown",
];

/// Shaped like a password: lowercase, a digit, and an uppercase letter or a
/// symbol ("Password11", "JBpass23$"). Serials, model numbers and hostnames
/// are uppercase or carry dots, colons and slashes, so they don't qualify.
fn password_shaped(t: &str) -> bool {
    let sym = |c: char| "!@#$%^&*+=?~".contains(c);
    t.chars().any(|c| c.is_ascii_lowercase())
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars().any(|c| c.is_ascii_uppercase() || sym(c))
        && !t.contains("://")
        && !t.starts_with("www.")
}

/// Passwords with no word to announce them: a line that is one
/// password-shaped token (a login written as user, then password, on lines
/// of their own), and anywhere, a token strong enough to be nothing else:
/// eight or more characters with upper, lower, digit and symbol
/// ("vpn: jsmith / Spring26$").
fn bare_passwords(text: &str) -> Vec<Range<usize>> {
    let sym = |c: char| "!@#$%^&*+=?~".contains(c);
    let mut out = Vec::new();
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let lead = body.len() - body.trim_start().len();
        let token = body.trim();
        let alone = !token.is_empty()
            && !token.contains(char::is_whitespace)
            && (6..=64).contains(&token.len())
            && !token.contains(['.', ':', '/', '\\', '='])
            // "USW-24-PoE" is a model; a hyphenated password has a symbol too.
            && (!token.contains('-') || token.chars().any(|c| "!@#$%^&*+?~".contains(c)))
            && password_shaped(token);
        if alone {
            let at = line_start + lead;
            out.push(at..at + token.len());
        } else {
            for word in body.split(char::is_whitespace) {
                let t = word.trim_matches(|c: char| ",;()[]{}\"'".contains(c));
                // Where `t` sits in `text`, taken from the slice itself:
                // counting "word plus one space" drifts after a space that
                // isn't one byte (a no-break space, U+3000).
                let start = t.as_ptr() as usize - text.as_ptr() as usize;
                let email = t
                    .split_once('@')
                    .is_some_and(|(_, d)| d.contains('.') && !d.ends_with('.'));
                if t.len() >= 8
                    && t.chars().any(|c| c.is_ascii_uppercase())
                    && t.chars().any(sym)
                    && password_shaped(t)
                    // "key=value" is read by the rules that know the key.
                    && !t.contains('=')
                    && !email
                {
                    out.push(start..start + t.len());
                }
            }
        }
        line_start += line.len();
    }
    out
}

/// The value after each password word, read like a sentence: after a link
/// ("is", "was", ":", "=") the first real word; with no link, the first word
/// that isn't filler, unless the sentence is about passwords ("password
/// policy", "password reset done") or just goes on ("password when
/// prompted"). Stops at the end of the line or sentence.
fn password_values(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    for m in PASSWORD.find_iter(text) {
        let line_end = text[m.end()..]
            .find('\n')
            .map_or(text.len(), |i| m.end() + i);
        // Tokens up to the line or sentence end; a quoted value is one token,
        // and ":x" / "=x" give up their separator.
        let mut toks: Vec<(Range<usize>, bool)> = Vec::new();
        let mut i = m.end();
        while i < line_end && toks.len() < 12 {
            let rest = &text[i..line_end];
            let skip = rest.len() - rest.trim_start().len();
            i += skip;
            if i >= line_end {
                break;
            }
            let rest = &text[i..line_end];
            let first = rest.chars().next().expect("non-empty");
            if matches!(first, ':' | '=') && !rest.starts_with("->") {
                toks.push((i..i + 1, true));
                i += 1;
                continue;
            }
            let len = if matches!(first, '"' | '\'') {
                // Unclosed, or right against the word ("password"): the
                // word's own quote, not a quoted value.
                match rest[1..].find(first) {
                    Some(j) if i != m.end() => j + 2,
                    _ => 1,
                }
            } else {
                rest.find(char::is_whitespace).unwrap_or(rest.len())
            };
            let word = rest[..len]
                .trim_matches(|c: char| ".,;:)(!?".contains(c))
                .to_lowercase();
            toks.push((
                i..i + len,
                LINKS.contains(&word.as_str()) || LINKS.contains(&&rest[..len]),
            ));
            i += len;
            // A sentence ends at ". " (a password can end in "!", so not there).
            if rest[..len].ends_with(['.', ';', '?']) {
                break;
            }
        }
        let word = |r: &Range<usize>| {
            text[r.clone()]
                .trim_matches(|c: char| ".,;:)(!?\"'".contains(c))
                .to_lowercase()
        };
        let pick = match toks.iter().position(|t| t.1) {
            // After "is"/"was" the sentence may just go on ("password is in
            // the vault"); after ":" or "=" whatever follows is the value.
            Some(link) => {
                let spoken = text[toks[link].0.clone()].chars().all(char::is_alphabetic);
                toks[link + 1..]
                    .iter()
                    .find(|t| {
                        !t.1 && !FILLER.contains(&word(&t.0).as_str()) && !word(&t.0).is_empty()
                    })
                    .filter(|t| {
                        let w = word(&t.0);
                        !spoken
                            || (!PLAIN.contains(&w.as_str()) && !NOT_VALUE.contains(&w.as_str()))
                    })
            }
            None => toks
                .iter()
                .find(|t| !FILLER.contains(&word(&t.0).as_str()) && !word(&t.0).is_empty())
                .filter(|t| {
                    let w = word(&t.0);
                    !NOT_VALUE.contains(&w.as_str()) && !PLAIN.contains(&w.as_str())
                }),
        };
        if let Some((r, _)) = pick {
            // "hunter2." keeps its full stop out of the redaction.
            let v = &text[r.clone()];
            let end = r.start + v.trim_end_matches(['.', ',', ';', ')']).len();
            if end > r.start {
                out.push(r.start..end);
            }
        }
    }
    out
}

/// Luhn check, so serials and part numbers aren't taken for card numbers.
fn luhn(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 1 {
                let d = d * 2;
                if d > 9 { d - 9 } else { d }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// A SHA-1 or SHA-256 the text calls a commit, hash or checksum: an
/// identifier, not a secret. Hex with no such word stays redacted, since
/// plenty of API keys are hex too.
fn named_hash(text: &str, at: usize, s: &str) -> bool {
    const WORDS: &[&str] = &[
        "commit", "sha", "sha1", "sha-1", "sha256", "sha-256", "hash", "checksum", "digest",
        "revision", "rev",
    ];
    if !matches!(s.len(), 40 | 64) || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    let before = text[..at].trim_end_matches([' ', ':', '=', '\t']);
    let word = before
        .rsplit(|c: char| c.is_whitespace())
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    WORDS.contains(&word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-'))
}

/// A long run that has letters and digits: a key, not a word or a number.
fn random_looking(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit()) && s.chars().any(|c| c.is_ascii_alphabetic())
}

/// Where earlier redactions left their markers.
pub fn markers(text: &str) -> Vec<Range<usize>> {
    marker_spans(text)
}

/// Worth redacting from notes when a loaded backup or export holds it as a
/// secret: long enough not to be a flag or a stray number, one line, and not
/// a stock word ("public", "admin") that would blank out ordinary text.
pub fn secret_value(v: &str) -> bool {
    const STOCK: &[&str] = &[
        "public",
        "private",
        "admin",
        "administrator",
        "password",
        "default",
        "none",
        "null",
        "true",
        "false",
        "changeme",
        "guest",
        "user",
        "root",
    ];
    let v = v.trim();
    let digits = v.chars().all(|c| c.is_ascii_digit());
    (4..=128).contains(&v.chars().count())
        && !v.contains('\n')
        && !v.starts_with('$')
        && (!digits || v.len() >= 6)
        && !STOCK.contains(&v.to_ascii_lowercase().as_str())
}

/// The technician's own calls: values to redact that nothing detects, and
/// detected values that are fine to keep.
#[derive(Clone, Debug, Default, PartialEq, Hash)]
pub struct Overrides {
    pub redact: Vec<String>,
    pub allow: Vec<String>,
    /// Secret values from the loaded backups and exports, matched as whole
    /// words. Memory only.
    pub known: Vec<String>,
}

impl Overrides {
    /// Redact `value` everywhere it appears (and stop allowing it).
    pub fn add_redact(&mut self, value: &str) -> bool {
        let v = value.trim();
        if v.chars().count() < 2 {
            return false;
        }
        self.allow.retain(|a| a != v);
        if !self.redact.iter().any(|r| r == v) {
            self.redact.push(v.to_string());
        }
        true
    }

    /// Keep `value` as written, wherever it appears.
    pub fn add_allow(&mut self, value: &str) {
        let v = value.trim();
        if v.is_empty() {
            return;
        }
        self.redact.retain(|r| r != v);
        if !self.allow.iter().any(|a| a == v) {
            self.allow.push(v.to_string());
        }
    }
}

impl Overrides {
    /// `self` with `local` on top: a field's own redact or keep wins over
    /// the shared one.
    pub fn merged(&self, local: &Overrides) -> Overrides {
        let mut out = self.clone();
        for v in &local.known {
            if !out.known.contains(v) {
                out.known.push(v.clone());
            }
        }
        for v in &local.redact {
            out.add_redact(v);
        }
        for v in &local.allow {
            out.add_allow(v);
        }
        out
    }

    /// Carry out a pick; the message says what happened.
    pub fn apply(&mut self, text: &str, pick: Pick) -> Result<&'static str, &'static str> {
        match pick {
            Pick::Redact(r) => {
                if !self.add_redact(&text[r]) {
                    return Err("Select at least two characters to redact");
                }
                Ok("Redacted by hand, wherever it appears")
            }
            Pick::Unredact(h) => {
                let v = text[h.span].trim().to_string();
                if h.kind == Kind::Manual && self.redact.contains(&v) {
                    self.redact.retain(|r| *r != v);
                } else {
                    self.add_allow(&v);
                }
                Ok("Kept as written, wherever it appears")
            }
        }
    }
}

/// What a Redact button does with a selection.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Redact(Range<usize>),
    Unredact(Hit),
}

/// Unredact the hit the selection or cursor sits in; otherwise redact the
/// selected text. None when there's nothing to do.
pub fn pick(text: &str, sel: Range<usize>, hits: &[Hit]) -> Option<Pick> {
    let inside = hits
        .iter()
        .find(|h| h.span.start <= sel.start && sel.end <= h.span.end && h.span.start < h.span.end);
    match inside {
        Some(h) if sel.is_empty() || h.span.start < sel.end => Some(Pick::Unredact(h.clone())),
        _ if !text.get(sel.clone())?.trim().is_empty() => Some(Pick::Redact(sel)),
        _ => None,
    }
}

/// Everything the pattern rules would redact, in order, without overlaps.
/// The rules read the text between photos, one stretch at a time: a photo
/// line (`![Photo](data:…)`, which the app writes) is most of a note's bytes
/// and never a credential, and reading it made Copy or Save of a note with
/// photos take seconds.
pub fn find(text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut at = 0;
    let end = text.len()..text.len();
    for photo in photo_lines(text).into_iter().chain([end]) {
        hits.extend(detect(&text[at..photo.start]).into_iter().map(|h| Hit {
            span: h.span.start + at..h.span.end + at,
            kind: h.kind,
        }));
        at = photo.end;
    }
    photo_safe_hits(text, hits)
}

/// What the technician asked for: hand picks and the loaded
/// configs' secrets, minus whatever they chose to keep. No pattern rules.
pub fn find_with(text: &str, ov: &Overrides) -> Vec<Hit> {
    let allowed = |span: &Range<usize>| ov.allow.iter().any(|a| a == text[span.clone()].trim());
    let mut hits: Vec<Hit> = Vec::new();
    let done: Vec<Range<usize>> = marker_spans(text);
    let fresh = |span: &Range<usize>| {
        !done
            .iter()
            .any(|d| span.start < d.end && d.start < span.end)
    };
    // A known secret counts as a whole word, so "admin1" doesn't blank out
    // "admin12" or a hostname that happens to contain it.
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    for v in ov.known.iter().filter(|v| !v.is_empty()) {
        for (i, _) in text.match_indices(v.as_str()) {
            let span = i..i + v.len();
            let (before, after) = (
                text[..i].chars().next_back(),
                text[span.end..].chars().next(),
            );
            if !word(before) && !word(after) && fresh(&span) && !allowed(&span) {
                hits.push(Hit {
                    span,
                    kind: Kind::Known,
                });
            }
        }
    }
    for v in ov.redact.iter().filter(|v| !v.is_empty()) {
        for (i, _) in text.match_indices(v.as_str()) {
            let span = i..i + v.len();
            if !done
                .iter()
                .any(|d| span.start < d.end && d.start < span.end)
            {
                hits.push(Hit {
                    span,
                    kind: Kind::Manual,
                });
            }
        }
    }
    photo_safe_hits(text, hits)
}

fn detect(text: &str) -> Vec<Hit> {
    let done: Vec<Range<usize>> = marker_spans(text);
    let fresh = |r: &Range<usize>| !done.iter().any(|d| r.start < d.end && d.start < r.end);
    let mut hits: Vec<Hit> = password_values(text)
        .into_iter()
        .chain(bare_passwords(text))
        .filter(|r| fresh(r))
        .map(|span| Hit {
            span,
            kind: Kind::Password,
        })
        .collect();
    for r in RULES.iter() {
        for c in r.re.captures_iter(text) {
            let Some(m) = c.get(r.group) else { continue };
            let s = m.as_str();
            if !fresh(&m.range()) {
                continue;
            }
            // The token this match sits in, for the URL check. Split rather
            // than "last space + 1": a no-break space is two bytes.
            let token = text[..m.start()]
                .rsplit(char::is_whitespace)
                .next()
                .unwrap_or("");
            let keep = match r.kind {
                // The number itself must pass Luhn; its CVV and expiry can't.
                Kind::Card => s.chars().filter(char::is_ascii_digit).count() < 12 || luhn(s),
                Kind::Token if s.len() >= 32 && !s.starts_with("AKIA") => {
                    random_looking(s) && !named_hash(text, m.start(), s)
                }
                Kind::Password | Kind::Patient => !s.trim().is_empty(),
                // user:password@host is a URL login, handled above.
                Kind::Email => !token.contains("://"),
                _ => true,
            };
            if keep {
                hits.push(Hit {
                    span: m.range(),
                    kind: r.kind,
                });
            }
        }
    }
    // ICD-10 codes on a line that says it's a diagnosis.
    for line in DX_LINE.find_iter(text) {
        for m in ICD10.find_iter(line.as_str()) {
            let span = line.start() + m.start()..line.start() + m.end();
            if fresh(&span) {
                hits.push(Hit {
                    span,
                    kind: Kind::Patient,
                });
            }
        }
    }
    merge(hits)
}

/// Earliest first; on overlap the first (wider, by rule order) wins.
fn merge(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by_key(|h| (h.span.start, std::cmp::Reverse(h.span.end)));
    let mut out: Vec<Hit> = Vec::new();
    for h in hits {
        match out.last_mut() {
            Some(last) if h.span.start < last.span.end => {
                last.span.end = last.span.end.max(h.span.end);
            }
            _ => out.push(h),
        }
    }
    out
}

/// The text with every hit replaced by `[🔑 REDACTED: kind]`. Line breaks
/// inside a hit are kept, so line N of the result is line N of the input.
pub fn sanitize(text: &str) -> (String, Vec<Hit>) {
    replace(text, find(text))
}

/// The technician's text with what they asked for replaced (`find_with`).
pub fn sanitize_with(text: &str, ov: &Overrides) -> (String, Vec<Hit>) {
    replace(text, find_with(text, ov))
}

fn replace(text: &str, hits: Vec<Hit>) -> (String, Vec<Hit>) {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for h in &hits {
        out += &text[at..h.span.start];
        out += &format!("[🔑 REDACTED: {}]", h.kind.label());
        out.extend(text[h.span.clone()].chars().filter(|&c| c == '\n'));
        at = h.span.end;
    }
    out += &text[at..];
    (out, hits)
}

/// "3 redacted: 2 passwords, 1 email".
pub fn summary(hits: &[Hit]) -> String {
    format!("{} redacted: {}", hits.len(), kinds(hits))
}

/// "2 passwords, 1 email".
pub fn kinds(hits: &[Hit]) -> String {
    let mut counts: Vec<(Kind, usize)> = Vec::new();
    for h in hits {
        match counts.iter_mut().find(|c| c.0 == h.kind) {
            Some(c) => c.1 += 1,
            None => counts.push((h.kind, 1)),
        }
    }
    counts.sort();
    let parts: Vec<String> = counts
        .iter()
        .map(|(k, n)| format!("{n} {}", if *n == 1 { k.label() } else { k.plural() }))
        .collect();
    parts.join(", ")
}

/// Each photo line: the whole `![Photo](data:…)`, without the spaces around it.
fn photo_lines(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if crate::photos::payload(line.trim()).is_some() {
            let start = offset + line.len() - line.trim_start().len();
            out.push(start..offset + line.trim_end().len());
        }
        offset += line.len();
    }
    out
}

/// Where each photo's encoded pixels are: from after `base64,` to its `)`.
fn photo_payloads(text: &str) -> Vec<Range<usize>> {
    photo_lines(text)
        .into_iter()
        .map(|l| l.start + text[l.clone()].find("base64,").unwrap_or(0) + 7..l.end - 1)
        .collect()
}

fn photo_safe_hits(text: &str, mut hits: Vec<Hit>) -> Vec<Hit> {
    // Encoded photo pixels are binary content, not text credentials.
    for p in photo_payloads(text) {
        hits.retain(|h| h.span.end <= p.start || h.span.start >= p.end);
    }
    merge(hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red(t: &str) -> String {
        sanitize(t).0
    }

    /// Config comments and pasted text carry whitespace that isn't one
    /// byte (a no-break space from Outlook or Word, U+3000). Stepping over
    /// it with `+ 1` sliced inside the character and aborted the app.
    #[test]
    fn whitespace_wider_than_a_byte() {
        assert_eq!(
            red("Contact\u{a0}jane@example.com"),
            "Contact\u{a0}[🔑 REDACTED: email]"
        );
        assert_eq!(
            red("see https://x.example/a\u{3000}bob@clinic.example"),
            "see https://x.example/a\u{3000}[🔑 REDACTED: email]"
        );
        // The bare password after a wide space is still found, and found
        // where it is.
        assert_eq!(
            red("a\u{3000}Spring26$x b"),
            "a\u{3000}[🔑 REDACTED: password] b"
        );
        assert_eq!(
            red("x\u{a0}y\u{2003}Winter25!Go z"),
            "x\u{a0}y\u{2003}[🔑 REDACTED: password] z"
        );
    }

    /// Every rule over text with secrets in it, cut short and with odd
    /// characters (wide spaces included) put in: never a panic.
    #[test]
    fn hostile_text_never_panics() {
        const SAMPLE: &str = "Contact jane@example.com or bob@clinic.example today\n\
            admin password: hunter2! and wifi PSK=abc123xyz\n\
            u: admin p: Tr0ub4dor (Spring26$x) https://bob:s3cret@nas.local/x\n\
            card 4111 1111 1111 1111 exp 12/29, key AKIAIOSFODNN7EXAMPLE\n\
            commit 3f9a1c0e7b2d4a6f8e0c1b3d5f7a9c2e4b6d8f0a for MRN 12345678\n";
        let ov = Overrides {
            known: vec!["hunter2!".into()],
            ..Default::default()
        };
        crate::hostile::each_text(SAMPLE, |t| {
            let (clean, hits) = sanitize(t);
            let _ = summary(&hits);
            let _ = markers(&clean);
            let _ = sanitize_with(t, &ov);
        });
    }

    #[test]
    fn credentials() {
        assert_eq!(
            red("admin password: hunter2!"),
            "admin password: [🔑 REDACTED: password]"
        );
        assert_eq!(red("Password hunter2"), "Password [🔑 REDACTED: password]");
        assert_eq!(
            red("wifi password is \"Spring 2026!\""),
            "wifi password is [🔑 REDACTED: password]"
        );
        assert_eq!(red("PSK=abc123xyz"), "PSK=[🔑 REDACTED: password]");
        assert_eq!(
            red("snmp community: public"),
            "snmp community: [🔑 REDACTED: password]"
        );
        assert_eq!(
            red("u: admin p: Tr0ub4dor"),
            "u: admin p: [🔑 REDACTED: password]"
        );
        assert_eq!(
            red("https://bob:s3cret@nas.local/x"),
            "https://bob:[🔑 REDACTED: password]@nas.local/x"
        );
        // Read like a sentence: the value after "was", not "was".
        assert_eq!(
            red("There is no way her password was hunter2."),
            "There is no way her password was [🔑 REDACTED: password]."
        );
        let r = red("password for the router is Spring2026!");
        assert_eq!(r, "password for the router is [🔑 REDACTED: password]");
        assert_eq!(red("pw:x1 then"), "pw:[🔑 REDACTED: password] then");
        assert_eq!(
            red("the password -> Tr0ub4dor"),
            "the password -> [🔑 REDACTED: password]"
        );
        assert_eq!(
            red("set the new password to Winter25"),
            "set the new password to [🔑 REDACTED: password]"
        );
        assert_eq!(red("password reset done"), "password reset done");
        assert_eq!(
            red("password policy requires 12 chars"),
            "password policy requires 12 chars"
        );
        assert_eq!(
            red("Password reset.\nnext line"),
            "Password reset.\nnext line"
        );
        assert_eq!(
            red("the api key was abc123"),
            "the api key was [🔑 REDACTED: password]"
        );
        // Not credentials.
        assert_eq!(
            red("the key issue is the uplink"),
            "the key issue is the uplink"
        );
        assert_eq!(red("reset the token ring"), "reset the token ring");
    }

    #[test]
    fn keys_and_tokens() {
        let pem =
            "before\n-----BEGIN PRIVATE KEY-----\nMIIEv\nabc\n-----END PRIVATE KEY-----\nafter";
        let (s, h) = sanitize(pem);
        assert_eq!(s, "before\n[🔑 REDACTED: key or certificate]\n\n\n\nafter");
        assert_eq!(s.lines().count(), pem.lines().count(), "line numbers kept");
        assert_eq!(h.len(), 1);
        assert!(red("api AKIAIOSFODNN7EXAMPLE here").contains("[🔑 REDACTED: token]"));
        assert!(red("ghp_abcdefghijklmnopqrstuvwxyz0123456789").contains("REDACTED"));
        assert!(red("k 3f9a1c0e7b2d4a6f8e0c1b3d5f7a9c2e4b6d8f0a").contains("REDACTED"));
        // Long but not random: a path or a word run stays.
        assert_eq!(
            red("see /var/log/unifi/server.log"),
            "see /var/log/unifi/server.log"
        );
        assert_eq!(
            red("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
    }

    #[test]
    fn personal_identifiers() {
        assert_eq!(red("SSN 123-45-6789"), "SSN [🔑 REDACTED: SSN]");
        assert_eq!(red("call 123-45-6789"), "call [🔑 REDACTED: SSN]");
        assert_eq!(
            red("card 4111 1111 1111 1111 ok"),
            "card [🔑 REDACTED: card number] ok"
        );
        assert_eq!(
            red("serial 1234 5678 9012 3456"),
            "serial 1234 5678 9012 3456",
            "fails Luhn"
        );
        assert_eq!(
            red("Patient: Jane Q. Doe\nnext"),
            "Patient: [🔑 REDACTED: patient detail]\nnext"
        );
        assert_eq!(red("DOB 01/02/1980"), "DOB [🔑 REDACTED: patient detail]");
        assert_eq!(red("MRN# 00123456"), "MRN# [🔑 REDACTED: patient detail]");
        assert_eq!(red("patient portal is down"), "patient portal is down");
        assert_eq!(
            red("mail jane.doe@clinic.org now"),
            "mail [🔑 REDACTED: email] now"
        );
        assert_eq!(red("(555) 123-4567"), "[🔑 REDACTED: phone]");
        assert_eq!(red("+1 555.123.4567"), "[🔑 REDACTED: phone]");
    }

    /// A real-world note's shape (names and values made up).
    #[test]
    fn notes_as_techs_write_them() {
        let t = "jane Doe, NEW USER - also needs vpn Copy Sam Lee\n    \
jdoe@example.com\n    JDpass23$\n         VPN: jane.doe / JDpass23%\n\n\
DSmith-LAPTOP - Out - Dan Smith\ndsmith\nPassword11\nNeeds sage credentials\n\
DSmith\n\nGV Edge Recording Manager - export data from old install: System > Export - \
give it a password when prompt comes up. Import it the same - Enter password you gave during export.";
        let r = red(t);
        for gone in ["JDpass23$", "JDpass23%", "Password11", "jdoe@example.com"] {
            assert!(!r.contains(gone), "{gone} left in:\n{r}");
        }
        for kept in [
            "a password when prompt",
            "Enter password you gave",
            "jane.doe",
            "DSmith-LAPTOP",
            "dsmith",
            "Needs sage credentials",
        ] {
            assert!(r.contains(kept), "{kept} redacted:\n{r}");
        }
        assert_eq!(summary(&sanitize(t).1), "4 redacted: 3 passwords, 1 email");
    }

    #[test]
    fn bare_values_need_the_shape() {
        // Strong anywhere; weaker only alone on a line.
        assert_eq!(
            red("login jsmith / Spring26$ ok"),
            "login jsmith / [🔑 REDACTED: password] ok"
        );
        assert_eq!(red("Welcome1\n"), "[🔑 REDACTED: password]\n");
        for t in [
            "Win11",
            "Office 365 E3",
            "SN 2CB8EDA78330",
            "USW-24-PoE",
            "fw SonicOS-7.3.3",
            "C:\\Users\\jsmith1",
            "https://portal.example.com/a?B=1&c=Zz9!",
            "Fixed on Win11!",
            "dlee134",
            "50% done, R&D",
        ] {
            assert_eq!(red(t), t);
        }
    }

    #[test]
    fn overrides_redact_and_allow() {
        let t = "Lockbox code 4471 at the door. License Office365\nlockbox again: 4471";
        assert_eq!(
            red(t),
            "Lockbox code 4471 at the door. License Office365\nlockbox again: 4471"
        );
        let mut ov = Overrides::default();
        assert!(ov.add_redact(" 4471 "));
        assert!(!ov.add_redact("x"));
        let (clean, hits) = sanitize_with(t, &ov);
        assert_eq!(
            clean,
            "Lockbox code [🔑 REDACTED: by hand] at the door. License Office365\nlockbox again: [🔑 REDACTED: by hand]"
        );
        assert_eq!(summary(&hits), "2 redacted: 2 picked by hand");

        // Notes aren't pattern-checked: only what the technician asked for.
        let t = "Office365\npassword: hunter2";
        assert!(sanitize_with(t, &Overrides::default()).1.is_empty());
        let mut ov = Overrides {
            known: vec!["Office365".into()],
            ..Default::default()
        };
        assert_eq!(sanitize_with(t, &ov).1.len(), 1);
        ov.add_allow("Office365");
        assert!(sanitize_with(t, &ov).1.is_empty());
        // Redacting it again takes it off the allow list.
        ov.add_redact("Office365");
        assert!(ov.allow.is_empty());
        assert_eq!(sanitize_with(t, &ov).1.len(), 1);
        // Twice is still a no-op.
        let once = sanitize_with(t, &ov).0;
        assert_eq!(sanitize_with(&once, &ov).0, once);
    }

    #[test]
    fn payment_address_and_diagnosis() {
        assert_eq!(
            red("Card 4111 1111 1111 1111 exp 09/29 cvv 123"),
            "Card [🔑 REDACTED: card number] exp [🔑 REDACTED: card number] cvv [🔑 REDACTED: card number]"
        );
        assert_eq!(
            red("Routing 021000021  Acct 000123456789"),
            "Routing [🔑 REDACTED: account number]  Acct [🔑 REDACTED: account number]"
        );
        assert_eq!(
            red("Lives at 418 Cypress Ln, West Monroe LA 71291"),
            "Lives at [🔑 REDACTED: address]"
        );
        assert_eq!(
            red("Dx: K02.9, E11.9. Prior anesthesia reaction 2019."),
            "Dx: [🔑 REDACTED: patient detail], [🔑 REDACTED: patient detail]. Prior anesthesia reaction 2019."
        );
        for kept in [
            "X0 to switch port 24, VLAN 30",
            "E11 error on the printer",
            "3 way switch in room 4",
            "fw expires 2027, renew account soon",
            "exp. 3 years in the field",
            "Ticket 2026-10-30-0418, P2, Block 4",
        ] {
            assert_eq!(red(kept), kept);
        }
    }

    /// From a technician's redaction test file.
    #[test]
    fn field_test_regressions() {
        for kept in [
            "git commit 3f9a2c1b8e7d6f5a4b3c2d1e0f9a8b7c6d5e4f3a",
            "Version 1.21.1, build 20261030      (not a date of birth or card)",
            "Reset password policy: minimum 14 characters.  (word \"password\" with no value)",
            "Password is in the vault, not here.",
        ] {
            assert_eq!(red(kept), kept);
        }
        // Still caught: a hash-shaped key with no commit/sha word, a DOB.
        assert!(red("api 3f9a2c1b8e7d6f5a4b3c2d1e0f9a8b7c6d5e4f3a").contains("REDACTED"));
        assert!(red("DOB 04/12/1961").contains("REDACTED"));
        assert!(red("date of birth: 1961-04-12").contains("REDACTED"));
        assert_eq!(
            red("password is hunter2"),
            "password is [🔑 REDACTED: password]"
        );
    }

    #[test]
    fn known_secrets() {
        let mut ov = Overrides {
            known: vec!["Bobcat2019".into(), "s3cr3t-ppsk".into()],
            ..Default::default()
        };
        let t = "staff wifi is Bobcat2019, guest is Bobcat20190\nppsk s3cr3t-ppsk.";
        let (clean, hits) = sanitize_with(t, &ov);
        assert_eq!(
            clean,
            "staff wifi is [🔑 REDACTED: from config], guest is Bobcat20190\nppsk [🔑 REDACTED: from config]."
        );
        assert_eq!(summary(&hits), "2 redacted: 2 from the config");
        // Unredact wins here too.
        ov.add_allow("Bobcat2019");
        assert_eq!(sanitize_with(t, &ov).1.len(), 1);

        // Twice is a no-op.
        let (clean, _) = sanitize_with(t, &ov);
        assert_eq!(sanitize_with(&clean, &ov).0, clean);
        assert!(secret_value("Bobcat2019") && !secret_value("public") && !secret_value("1"));
        assert!(!secret_value("1234") && secret_value("843921") && !secret_value("$6$salt$hash"));
    }

    /// The hand-written marker search finds what the pattern it replaced
    /// did, `\[(?:🔑 )?REDACTED: [^\]\n]*\]`, edge cases included.
    #[test]
    fn markers_are_found_as_the_pattern_found_them() {
        let pattern = crate::re::new(r"\[(?:🔑 )?REDACTED: [^\]\n]*\]");
        for t in [
            "",
            "[REDACTED: ]",
            "[[REDACTED: x]]",
            "[REDACTED: cut\noff] then [REDACTED: ok]",
            "[REDACTED: never closed",
            "[🔑 REDACTED: by hand][REDACTED: two]",
            "[🔑REDACTED: no space] [🔑 REDACTED: é ü \u{65E5}\u{672C}]",
            "[redacted: lower] [REDACTED:no space] []",
        ] {
            let want: Vec<_> = pattern.find_iter(t).map(|m| m.range()).collect();
            assert_eq!(markers(t), want, "{t:?}");
        }
    }

    /// The rules skip a photo's pixels, but still find what's around it:
    /// on the line before, on the line after, and between two photos.
    #[test]
    fn secrets_around_photos_are_found_and_photos_kept() {
        let photo = format!(
            "![Photo](data:image/jpeg;base64,{})",
            "QUJD+/9a".repeat(500)
        );
        let t = format!(
            "password: hunter22!\n{photo}\nbob@example.com\n{photo}\n{photo}\napi key = Xk29fjQ7"
        );
        let (out, hits) = sanitize(&t);
        assert_eq!(hits.len(), 3, "{hits:?}");
        assert!(!out.contains("hunter22!") && !out.contains("bob@") && !out.contains("Xk29fjQ7"));
        assert_eq!(
            out.matches(photo.as_str()).count(),
            3,
            "every photo left whole"
        );
    }

    #[test]
    fn markers_old_and_new_are_left_alone() {
        let t = "pw: [REDACTED: password] and [🔑 REDACTED: by hand]";
        assert_eq!(markers(t).len(), 2);
        assert_eq!(red(t), t);
        assert_eq!(red("password: x1"), "password: [🔑 REDACTED: password]");
    }

    #[test]
    fn local_overrides_win() {
        let mut notes = Overrides::default();
        notes.add_redact("4471");
        notes.add_allow("Office365");
        let mut field = Overrides::default();
        field.add_allow("4471");
        field.add_redact("Office365");
        let m = notes.merged(&field);
        assert_eq!(
            (m.redact, m.allow),
            (vec!["Office365".to_string()], vec!["4471".to_string()])
        );
        // Unredacting a shared pick from a field keeps it there, not by removing the
        // shared one.
        let t = "code 4471";
        let hits = find_with(t, &notes);
        let mut field = Overrides::default();
        let p = pick(t, 6..6, &hits).unwrap();
        field.apply(t, p).unwrap();
        assert!(find_with(t, &notes.merged(&field)).is_empty());
        assert!(pick(t, 0..0, &[]).is_none());
    }

    #[test]
    fn network_facts_survive() {
        let t = "gw 10.0.2.1, AP 80:2a:a8:40:69:ec on port 24, VLAN 30, fw 6.6.77.15402, 2026-10-30 07:30, \
uplink fe80::1, id 677d5c3b0b20927705d44671, U7LR";
        assert_eq!(red(t), t);
    }

    #[test]
    fn sanitizing_twice_changes_nothing() {
        let t = "password: x1\nPatient: Bob\nkey = abc";
        let once = red(t);
        assert_eq!(red(&once), once);
        assert_eq!(
            summary(&sanitize(t).1),
            "3 redacted: 2 passwords, 1 patient detail"
        );
    }
}
