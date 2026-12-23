use std::borrow::Cow;
use std::sync::LazyLock;

use regex::{Captures, Regex, Replacer};

pub const REMOVED: &str = "[removed]";

const RANDOM: usize = 24;
const STORAGE_SECRETS: [usize; 2] = [31, 40];

struct Rules {
    pem: Regex,
    header: Regex,
    scheme: Regex,
    quoted: Regex,
    phrase: Regex,
    named: Regex,
    spoken: Regex,
    userinfo: Regex,
    query: Regex,
    shaped: Regex,
    code: Regex,
    pairing: Regex,
    recovery: Regex,
    word: Regex,
}

const SECRET: &str = r"(?:pass(?:word|wd|phrase|code)|secret|token|credential|session|cookie|\bpin\b|\botp\b|(?:api|access|private|recovery)[ _-]?key|(?:sign[ -]?in|signin|login|pairing|setup|recovery|verification|user|device|one[ -]time|security|confirmation|authorization|auth)[ _-]?code)";

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let rule = |pattern: &str| Regex::new(pattern).unwrap_or_else(|_| unreachable!());
    Rules {
        pem: rule(r"(?s)-----BEGIN [A-Z ]+-----.*?(?:-----END [A-Z ]+-----|\z)"),
        header: rule(r"(?i)\b((?:proxy-)?authorization|(?:set-)?cookie|x-[a-z-]*key)\b(\W{0,3}[:=]\s*)[^\r\n]+"),
        scheme: rule(r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{6,}"),
        quoted: rule(&format!(
            r#"(?i)([\w-]*{SECRET}[\w-]*)(\\?["']?\s*[:=]\s*)\\?["'][^"'\r\n]*["']"#
        )),
        phrase: rule(r#"(?i)([\w-]*pass(?:word|wd|phrase|code)[\w-]*)(\s*[:=]\s*)[^\s"'&][^\r\n&]*"#),
        named: rule(&format!(
            r#"(?i)([\w-]*{SECRET}[\w-]*)(["']?\s*(?:[:=]|=>)\s*)(?:\[removed\]|["']?[^\s"',;&}})\]]+)"#
        )),
        spoken: rule(&format!(r"(?i)({SECRET})(\s+(?:is|was|are|to|for \S+ is)\s+)[^\r\n]+")),
        userinfo: rule(r"([A-Za-z][A-Za-z0-9+.-]*://)[^\s/@]+@"),
        query: rule(
            r"(?i)([?&](?:code|state|ticket|key|sig|signature|nonce|invite|handoff|code_verifier|code_challenge)=)[^&\s]+",
        ),
        shaped: rule(
            r"\b(?:eyJ[A-Za-z0-9_-]{6,}(?:\.[A-Za-z0-9_-]+){1,2}|(?:sk|pk|rk|ghp|gho|ghs|ghu|github_pat|glpat|xox[abeprs]|wpk|wpa|wpt|hf|whsec|ya29)[-_.][A-Za-z0-9._-]{6,}|(?:AKIA|ASIA|AIza)[A-Za-z0-9_-]{8,})",
        ),
        code: rule(
            r"(?i)\b(error |status |exit |country |reason )?(code)(\W{1,3})([A-Z0-9]{4,12}(?:-[A-Z0-9]{3,6})?)\b",
        ),
        pairing: rule(r"\b(?:[2-9BCDFGHJKMNPQRSTVWXYZ]{8}|[A-Z0-9]{4,5}-[A-Z0-9]{4,5}(?:-[A-Z0-9]{4,5}){0,3})\b"),
        recovery: rule(r"(?i)\b[A-Z0-9]{4}(?:(?:%[0-9A-F]{2}|[\W_]){1,3}[A-Z0-9]{4}){7}\b"),
        word: rule(r"[A-Za-z0-9_+/=-]{12,}"),
    }
});

fn swap<'a>(text: Cow<'a, str>, rule: &Regex, with: impl Replacer) -> Cow<'a, str> {
    match rule.replace_all(&text, with) {
        Cow::Borrowed(_) => text,
        Cow::Owned(changed) => Cow::Owned(changed),
    }
}

fn group<'a>(found: &'a Captures<'_>, at: usize) -> &'a str {
    found.get(at).map_or("", |part| part.as_str())
}

pub fn text(text: &str) -> Cow<'_, str> {
    let rules = &*RULES;
    let kept = |found: &Captures<'_>| format!("{}{}{REMOVED}", group(found, 1), group(found, 2));
    let text = swap(Cow::Borrowed(text), &rules.pem, REMOVED);
    let text = swap(text, &rules.header, kept);
    let text = swap(text, &rules.scheme, |found: &Captures<'_>| {
        format!("{} {REMOVED}", group(found, 1))
    });
    let text = swap(text, &rules.recovery, |found: &Captures<'_>| {
        let whole = group(found, 0);
        if whole.bytes().any(|b| b.is_ascii_digit()) {
            REMOVED.to_owned()
        } else {
            whole.to_owned()
        }
    });
    let text = swap(text, &rules.quoted, kept);
    let text = swap(text, &rules.phrase, kept);
    let text = swap(text, &rules.named, kept);
    let text = swap(text, &rules.spoken, kept);
    let text = swap(text, &rules.userinfo, |found: &Captures<'_>| {
        format!("{}{REMOVED}@", group(found, 1))
    });
    let text = swap(text, &rules.query, |found: &Captures<'_>| {
        format!("{}{REMOVED}", group(found, 1))
    });
    let text = swap(text, &rules.shaped, REMOVED);
    let text = swap(text, &rules.code, |found: &Captures<'_>| {
        let value = group(found, 4);
        let harmless = !group(found, 1).is_empty() || !value.bytes().any(|b| b.is_ascii_digit() || b == b'-');
        if harmless {
            group(found, 0).to_owned()
        } else {
            format!("{}{}{REMOVED}", group(found, 2), group(found, 3))
        }
    });
    let text = swap(text, &rules.pairing, |found: &Captures<'_>| {
        let whole = group(found, 0);
        if whole.bytes().all(|b| b.is_ascii_digit()) {
            whole.to_owned()
        } else {
            REMOVED.to_owned()
        }
    });
    swap(text, &rules.word, |found: &Captures<'_>| {
        let whole = group(found, 0);
        if random(whole) {
            REMOVED.to_owned()
        } else {
            whole.to_owned()
        }
    })
}

pub fn looks_secret(word: &str) -> bool {
    text(word) != word
}

pub fn uuid(word: &str) -> bool {
    let mut groups = word.split('-');
    let shaped = [8, 4, 4, 4, 12].into_iter().all(|length| {
        groups
            .next()
            .is_some_and(|group| group.len() == length && group.bytes().all(|b| b.is_ascii_hexdigit()))
    });
    shaped && groups.next().is_none()
}

fn holds_storage_secret(word: &str) -> bool {
    let starts = word.match_indices(['/', '=']).map(|(at, _)| at + 1);
    std::iter::once(0).chain(starts).any(|start| {
        let rest = word.get(start..).unwrap_or_default();
        STORAGE_SECRETS.into_iter().any(|length| {
            let ends = rest.len() == length || matches!(rest.as_bytes().get(length), Some(b'/' | b'='));
            ends && rest.get(..length).is_some_and(storage_secret)
        })
    })
}

fn storage_secret(word: &str) -> bool {
    let has = |kind: fn(&u8) -> bool| word.bytes().any(|b| kind(&b));
    has(u8::is_ascii_digit) && has(u8::is_ascii_uppercase) && has(u8::is_ascii_lowercase)
}

fn random(word: &str) -> bool {
    if holds_storage_secret(word) {
        return true;
    }
    if word.contains('+') || word.ends_with('=') {
        let letters = word.bytes().filter(u8::is_ascii_alphanumeric).count();
        return letters >= RANDOM;
    }
    word.split('/').any(|part| {
        let mixed = part.bytes().any(|b| b.is_ascii_digit())
            || (part.bytes().any(|b| b.is_ascii_uppercase())
                && part.bytes().any(|b| b.is_ascii_lowercase())
                && !part.contains('_'));
        part.len() >= RANDOM && mixed && !uuid(part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_removed_in_every_way_it_is_written() {
        let token = "q7Jx0aVb3TzNcW5rYpLm8sKdHf2GuEi4oXy6BnAQwZt";
        for (written, secret) in [
            (r#"{"password":"plain horse battery"}"#.to_owned(), "horse"),
            (r#"{\"password\":\"plain horse battery\"}"#.to_owned(), "horse"),
            ("password=hunter-two next".to_owned(), "hunter"),
            ("new_password: hunter-two".to_owned(), "hunter"),
            ("my password is plain horse battery".to_owned(), "horse"),
            ("Authorization: Bearer short-one".to_owned(), "short-one"),
            ("cookie: a=1; wordperch-reader=xyz".to_owned(), "xyz"),
            ("sent Bearer abcdef".to_owned(), "abcdef"),
            (format!("the server said {token} twice"), token),
            ("sk-or-v1-abcdefgh".to_owned(), "abcdefgh"),
            ("wpk_abcdefgh".to_owned(), "abcdefgh"),
            ("https://ann:hunter@home.test/x".to_owned(), "hunter"),
            ("/callback?state=s1&code=c0de".to_owned(), "c0de"),
            ("pairing code BCDF2345".to_owned(), "BCDF2345"),
            ("type BCDFGHJK on the TV".to_owned(), "BCDFGHJK"),
            ("enter WDJB-MJHT now".to_owned(), "WDJB"),
            ("your code: 481516".to_owned(), "481516"),
            ("sign-in code is 4815".to_owned(), "4815"),
            ("eyJhbGciOiJI.eyJzdWIiOiIx.c2ln".to_owned(), "eyJzdWI"),
            (
                "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----".to_owned(),
                "AAAA",
            ),
            ("9f86d081884c7d659a2feaa0c55ad015".to_owned(), "9f86d081"),
            (
                "sent vN3/xQ7mZ2pLk9/RtB4wYc8HsJ5/dGf6TaUe1Xo0 there".to_owned(),
                "RtB4wYc8HsJ5",
            ),
            (
                "/books/vN3/xQ7mZ2pLk9/RtB4wYc8HsJ5/dGf6TaUe1Xo0/search".to_owned(),
                "RtB4wYc8HsJ5",
            ),
            ("K00/5xQ7mZ2pLk9RtB4w/Yc8HsJ5dGf".to_owned(), "5xQ7mZ2pLk9RtB4w"),
            ("4HKQ-9TWC-7NYD-PX3G-RM6E-VJ4A-C9FT-7QKX".to_owned(), "7QKX"),
            ("typed 4hkq 9twc 7nyd px3g rm6e vj4a c9ft 7qkx".to_owned(), "rm6e"),
            ("recoveryKey: 4hkq9twc".to_owned(), "4hkq9twc"),
            (
                "/api/4hkq%209twc%207nyd%20px3g%20rm6e%20vj4a%20c9ft%207qkx".to_owned(),
                "rm6e",
            ),
            ("4HKQ-9TWC-\n7NYD-PX3G-\nRM6E-VJ4A-\nC9FT-7QKX".to_owned(), "RM6E"),
            ("4hkq9twc7nydpx3grm6evj4ac9ft7qkx".to_owned(), "rm6e"),
        ] {
            let cleaned = text(&written);
            assert!(!cleaned.contains(secret), "{written} -> {cleaned}");
            assert!(cleaned.contains(REMOVED), "{written} -> {cleaned}");
        }
    }

    #[test]
    fn ordinary_words_stay() {
        for written in [
            "the database is locked",
            "error code 503 after 1200 ms",
            "book 3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "crates/intelligence/src/providers/plugged/voice.rs:248",
            "It was the best of times, it was the worst of times.",
            "reader_unavailable",
            "claude-opus-5",
            "that book with some very long good ones",
            "the_statement_had_a_very_long_snake_case_name",
        ] {
            assert_eq!(text(written), written);
        }
    }

    #[test]
    fn a_password_of_several_words_goes_as_a_whole() {
        for written in ["password=four plain words here", "Passphrase: four plain words here"] {
            let clean = text(written).into_owned();
            assert!(!clean.contains("plain") && clean.ends_with(REMOVED), "{clean}");
        }
        let next = text("password=four plain words\nthe library is asleep").into_owned();
        assert!(next.ends_with("\nthe library is asleep"), "{next}");
    }

    #[test]
    fn cleaning_twice_changes_nothing_more() {
        let once = text("password=abc token: q7Jx0aVb3TzNcW5rYpLm8sKdHf2GuEi4oXy6BnAQwZt").into_owned();
        assert_eq!(text(&once), once);
    }
}
