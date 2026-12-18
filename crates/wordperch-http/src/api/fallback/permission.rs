//! Kotlin's `requiredPermission`: the permission a request needs beyond being signed in, by method and path below the
//! base path. Its routes check these themselves in Rust (`edition::permitted`); a path no route takes is checked here.

use std::sync::LazyLock;

use axum::http::Method;
use regex::Regex;
use wordperch_accounts::permissions::ReaderPermissions;

type Allows = fn(&ReaderPermissions) -> bool;

const UPLOAD: Allows = |p| p.upload;
const METADATA: Allows = |p| p.metadata;
const INTELLIGENCE: Allows = |p| p.intelligence;
const DOWNLOAD: Allows = |p| p.download;

struct Patterns {
    enrichments: Regex,
    book_intelligence: Regex,
    book_ai: Regex,
    study_ai: Regex,
    publication_export: Regex,
}

static PATTERNS: LazyLock<Patterns> = LazyLock::new(|| {
    let anchored = |pattern: &str| Regex::new(&format!("^(?:{pattern})$")).unwrap_or_else(|_| unreachable!());
    Patterns {
        enrichments: anchored("/api/v2/editions/[^/]+/enrichments(/.*)?"),
        book_intelligence: anchored("/api/v2/me/books/[^/]+/intelligence"),
        // The voice bookmarks and the study prompt were retired (M10 slice S5h), from Kotlin's patterns too.
        book_ai: anchored("/api/v2/(display/)?books/[^/]+/(ask|study|read-to-place|xray/person)"),
        study_ai: anchored("/api/v2/editions/[^/]+/(study-notes|study-jobs)(/.*)?"),
        publication_export: anchored("/api/v2/editions/[^/]+/publication/export"),
    }
});

/// What `method path` needs, read from the reader's permissions; `None` when only signing in is.
pub(super) fn required(method: &Method, path: &str) -> Option<Allows> {
    if !path.starts_with("/api/v2/") {
        return None;
    }
    let p = &*PATTERNS;
    let reads = method == Method::GET || method == Method::HEAD;
    let intelligence = path.starts_with("/api/v2/intelligence/")
        || path == "/api/v2/assistant/turns"
        || path == "/api/v2/me/intelligence/devices"
        || path.starts_with("/api/v2/me/intelligence/devices/")
        || (!reads && (path == "/api/v2/me/intelligence" || p.book_intelligence.is_match(path)))
        || p.book_ai.is_match(path)
        || p.study_ai.is_match(path)
        || ((method == Method::POST || method == Method::PATCH)
            && (path == "/api/v2/me/agents" || path.starts_with("/api/v2/me/agents/")));
    if method == Method::POST && (path == "/api/v2/me/import" || path == "/api/v2/metadata/imports") {
        Some(UPLOAD)
    } else if !reads && path == "/api/v2/metadata/exports" {
        None
    } else if !reads
        && (p.enrichments.is_match(path) || path == "/api/v2/metadata" || path.starts_with("/api/v2/metadata/"))
    {
        Some(METADATA)
    } else if intelligence {
        Some(INTELLIGENCE)
    } else if p.publication_export.is_match(path) {
        Some(DOWNLOAD)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Method;
    use wordperch_accounts::permissions::ReaderPermissions;

    use super::required;

    /// The permission each path needs, named by the one flag a reader without it lacks.
    fn needs(method: &Method, path: &str) -> Option<&'static str> {
        let allows = required(method, path)?;
        let all = ReaderPermissions::default();
        let without = |flag: &str| {
            let mut p = all.clone();
            match flag {
                "upload" => p.upload = false,
                "metadata" => p.metadata = false,
                "intelligence" => p.intelligence = false,
                _ => p.download = false,
            }
            p
        };
        ["upload", "metadata", "intelligence", "download"]
            .into_iter()
            .find(|f| !allows(&without(f)))
    }

    #[test]
    fn paths_need_what_kotlin_says() {
        let cases = [
            (Method::POST, "/api/v2/me/import", Some("upload")),
            (Method::POST, "/api/v2/metadata/exports", None),
            (Method::POST, "/api/v2/metadata/anything", Some("metadata")),
            (Method::GET, "/api/v2/metadata/anything", None),
            (Method::PATCH, "/api/v2/editions/e/enrichments/a/b", Some("metadata")),
            (Method::GET, "/api/v2/intelligence/zzz", Some("intelligence")),
            (Method::HEAD, "/api/v2/me/intelligence/devices/x", Some("intelligence")),
            (Method::GET, "/api/v2/me/intelligence", None),
            (Method::PUT, "/api/v2/me/intelligence", Some("intelligence")),
            (Method::GET, "/api/v2/display/books/b/xray/person", Some("intelligence")),
            (Method::GET, "/api/v2/editions/e/study-notes/x", Some("intelligence")),
            (Method::DELETE, "/api/v2/me/agents/a", None),
            (Method::PATCH, "/api/v2/me/agents/a", Some("intelligence")),
            (Method::GET, "/api/v2/editions/e/publication/export", Some("download")),
            (Method::GET, "/api/v2/editions/e/publication/export/x", None),
            (Method::GET, "/opds/intelligence/x", None),
        ];
        for (method, path, expected) in cases {
            assert_eq!(needs(&method, path), expected, "{method} {path}");
        }
    }
}
