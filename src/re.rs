//! Regular expressions, through regex-lite rather than regex: regex's
//! Unicode tables were 1.3 MiB of the download (#163).
//!
//! regex-lite's `\d`, `\w`, `\b` and `(?i)` are ASCII-only, which is what
//! every pattern here is written for (keywords, hex, addresses, ports). Where
//! `\b` differs, next to a letter like é, the redaction rules match more, not
//! less. `\s` is the one that mattered: [`new`] widens it back to every
//! Unicode space, as regex had it, so a no-break space pasted from a web
//! page or Word still separates "password:" from its value.

pub use regex_lite::{Captures, Regex};

/// Unicode's white space (regex's `\s`), as members of a `[…]` class.
const SPACE: &str =
    r"\t\n\x0B\x0C\r \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}";

/// `pattern` compiled, with `\s` and `\S` meaning Unicode white space.
/// Every pattern is a constant, so a bad one is a bug: it panics.
pub fn new(pattern: &str) -> Regex {
    Regex::new(&widen(pattern)).unwrap_or_else(|e| panic!("bad pattern {pattern:?}: {e}"))
}

/// `\s` → `[SPACE]`, `\S` → `[^SPACE]`, and `\s` inside a class → its
/// members. Escapes and nested classes (`[[:alpha:]]`) are followed, so an
/// escaped `\\s` or a `\[` stays as it is.
fn widen(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + 96);
    let mut chars = pattern.chars().peekable();
    // How deep inside `[…]` we are.
    let mut class = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('s') if class == 0 => {
                    out.push('[');
                    out.push_str(SPACE);
                    out.push(']');
                }
                Some('S') if class == 0 => {
                    out.push_str("[^");
                    out.push_str(SPACE);
                    out.push(']');
                }
                Some('s') => out.push_str(SPACE),
                // `[^\S…]` can't be written as members; no pattern needs it.
                Some('S') => panic!("\\S inside a class in {pattern:?}"),
                Some(n) => {
                    out.push('\\');
                    out.push(n);
                }
                None => out.push('\\'),
            },
            '[' => {
                class += 1;
                out.push('[');
                // A `]` straight after `[` or `[^` is a member, not the end.
                if chars.peek() == Some(&'^') {
                    out.push(chars.next().unwrap_or('^'));
                }
                if chars.peek() == Some(&']') {
                    out.push(chars.next().unwrap_or(']'));
                }
            }
            ']' if class > 0 => {
                class -= 1;
                out.push(']');
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every space regex's `\s` matched still matches, in and out of a class.
    #[test]
    fn white_space_is_unicodes() {
        let spaces = [
            '\t', '\n', '\x0B', '\x0C', '\r', ' ', '\u{85}', '\u{A0}', '\u{1680}', '\u{2000}',
            '\u{2005}', '\u{200A}', '\u{2028}', '\u{2029}', '\u{202F}', '\u{205F}', '\u{3000}',
        ];
        let s = new(r"^a\sb$");
        let not_s = new(r"^a\Sb$");
        let in_class = new(r"^a[\s:]b$");
        let negated = new(r"^a[^\s:]b$");
        for c in spaces {
            let t = format!("a{c}b");
            assert!(s.is_match(&t), "\\s and U+{:04X}", c as u32);
            assert!(!not_s.is_match(&t), "\\S and U+{:04X}", c as u32);
            assert!(in_class.is_match(&t), "[\\s:] and U+{:04X}", c as u32);
            assert!(!negated.is_match(&t), "[^\\s:] and U+{:04X}", c as u32);
        }
        // Not spaces: a zero-width space, a letter, a colon.
        for c in ['\u{200B}', 'x', 'é'] {
            let t = format!("a{c}b");
            assert!(!s.is_match(&t) && not_s.is_match(&t), "U+{:04X}", c as u32);
        }
        assert!(in_class.is_match("a:b") && !negated.is_match("a:b"));
    }

    #[test]
    fn escapes_and_nested_classes_are_left_alone() {
        assert_eq!(widen(r"\\s"), r"\\s");
        assert_eq!(widen(r"\[s\]"), r"\[s\]");
        assert_eq!(widen(r"[]s]"), r"[]s]");
        assert_eq!(widen(r"[[:alpha:]]\d"), r"[[:alpha:]]\d");
        assert!(new(r"^[[:alpha:]]\s[]x]$").is_match("q\u{A0}]"));
    }

    /// A password written with a no-break space before its value (pasted
    /// from a web page) is still found.
    #[test]
    fn a_no_break_space_still_separates_a_password() {
        for note in [
            "wifi password:\u{A0}Hunter22!",
            "password\u{A0}:\u{A0}Hunter22!",
            "key\u{3000}=\u{3000}Hunter22!",
        ] {
            let hits = crate::redact::find(note);
            assert!(
                hits.iter()
                    .any(|h| note[h.span.clone()].contains("Hunter22!")),
                "{note:?}: {hits:?}"
            );
        }
    }
}
