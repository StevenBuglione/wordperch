use crate::word::Label;

const KNOWN: &[(&str, &[&str])] = &[
    (
        "disk_full",
        &["disk is full", "disk full", "no space left", "storage full"],
    ),
    (
        "database_busy",
        &["database is locked", "database is busy", "database table is locked"],
    ),
    ("database_damaged", &["disk image is malformed", "not a database"]),
    ("schema_mismatch", &["no such table", "no such column", "newer build"]),
    ("constraint_failed", &["constraint failed"]),
    ("timed_out", &["timed out", "timeout", "deadline", "took too long"]),
    ("connection_refused", &["connection refused"]),
    (
        "connection_lost",
        &[
            "connection reset",
            "broken pipe",
            "connection closed",
            "ended early",
            "unexpected eof",
        ],
    ),
    (
        "name_not_found",
        &[
            "dns error",
            "failed to lookup",
            "name or service not known",
            "no address",
        ],
    ),
    ("certificate_refused", &["certificate", "tls", "handshake"]),
    (
        "unreachable",
        &[
            "couldn't be reached",
            "error sending request",
            "unreachable",
            "not reachable",
        ],
    ),
    (
        "permission_denied",
        &["permission denied", "operation not permitted", "read-only file system"],
    ),
    ("not_found", &["not found", "no such file", "404"]),
    ("too_large", &["too large", "limited to"]),
    (
        "unauthorized",
        &[
            "unauthorized",
            "401",
            "403",
            "forbidden",
            "key rejected",
            "refused the key",
        ],
    ),
    ("rate_limited", &["429", "too many requests", "rate limit"]),
    (
        "unreadable",
        &[
            "expected value",
            "invalid type",
            "missing field",
            "eof while parsing",
            "invalid utf-8",
            "trailing characters",
        ],
    ),
    ("out_of_memory", &["out of memory", "cannot allocate"]),
    ("stopped", &["cancelled", "canceled", "was stopped", "shutting down"]),
    ("panicked", &["panicked"]),
];

pub fn of(text: &str) -> Label {
    let lower = text.to_ascii_lowercase();
    KNOWN
        .iter()
        .find(|(_, signs)| signs.iter().any(|sign| lower.contains(sign)))
        .map_or(Label::new("other"), |(name, _)| Label::new(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_becomes_a_word_of_ours_and_never_its_own_text() {
        for (text, name) in [
            ("SQLite failed: database is locked", "database_busy"),
            ("No space left on device (os error 28)", "disk_full"),
            ("error sending request for url (http://ann:pw@home/)", "unreachable"),
            ("Call me Ishmael.", "other"),
        ] {
            assert_eq!(of(text).as_str(), name);
        }
    }
}
