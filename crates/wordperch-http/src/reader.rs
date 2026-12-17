//! The web reader's files, served as Kotlin's `staticFiles("/reader/")` in `Main.kt` serves them.
//!
//! - A gzip copy (`name.gz`) is sent when the client accepts gzip, with `Content-Encoding: gzip` and `Vary`.
//! - Files named by their content hash are cached for a year as immutable. `index.html`, scripts, Wasm, JSON and
//!   `.bin` files are revalidated (`no-cache`) by an ETag: the SHA-256 of the representation sent. Everything else
//!   is cached for a day.
//! - `If-None-Match` and `If-Modified-Since` answer 304; ranges are ignored, as Kotlin has no partial content.
//!
//! Anything this can't answer exactly as Kotlin does returns `None`, and the request goes to Kotlin: a missing file,
//! a directory other than the reader's root, an odd path, or a type not in [`content_type`].

use std::collections::HashMap;
use std::io::Read as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use percent_encoding::percent_decode_str;
use regex::Regex;
use sha2::{Digest as _, Sha256};
use tokio_util::io::ReaderStream;

/// A build output named by its content hash, such as `6c56c39d16176f79727d.wasm`.
static HASHED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]{16,}\.[a-z0-9.]+$").unwrap_or_else(|_| unreachable!()));

/// ETags already computed, by everything that identifies the file's contents. The real path differs between
/// releases, since each release is its own folder behind the `current` link, so a switch never reuses a tag.
type Tags = HashMap<(PathBuf, u64, u64, u64, SystemTime), String>;

#[derive(Debug)]
pub(crate) struct Reader {
    root: PathBuf,
    tags: Mutex<Tags>,
}

/// One file to send.
struct Found {
    path: PathBuf,
    /// The name the rules use: the file's name without a `.gz` the server chose.
    name: String,
    content_type: &'static str,
    gzip: bool,
}

impl Reader {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            tags: Mutex::default(),
        }
    }

    /// The reply for `/reader/{relative}`, or `None` to let Kotlin answer.
    pub(crate) async fn serve(&self, relative: &str, request: &HeaderMap) -> Option<Response> {
        let found = self.find(relative, accepts_gzip(request))?;
        let metadata = tokio::fs::metadata(&found.path).await.ok()?;
        let modified = metadata.modified().ok()?;
        let tag = if HASHED.is_match(&found.name) || !revalidated(&found.name) {
            None
        } else {
            Some(self.tag(&found.path, &metadata, modified).await?)
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(cache_control(&found.name)),
        );
        headers.insert(
            header::LAST_MODIFIED,
            HeaderValue::from_str(&httpdate::fmt_http_date(modified)).ok()?,
        );
        if let Some(tag) = &tag {
            headers.insert(header::ETAG, HeaderValue::from_str(&format!("\"{tag}\"")).ok()?);
        }
        if not_modified(request, tag.as_deref(), modified) {
            return Some((StatusCode::NOT_MODIFIED, headers).into_response());
        }
        if found.gzip {
            headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
            headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        }
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(found.content_type));
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(metadata.len()));
        let file = tokio::fs::File::open(&found.path).await.ok()?;
        Some((StatusCode::OK, headers, Body::from_stream(ReaderStream::new(file))).into_response())
    }

    /// The file a request names, refusing anything that could leave the reader's folder.
    fn find(&self, relative: &str, gzip: bool) -> Option<Found> {
        let mut path = self.root.clone();
        let mut name = None;
        if relative.is_empty() {
            path.push("index.html");
            name = Some("index.html".to_owned());
        } else {
            for segment in relative.split('/') {
                let segment = percent_decode_str(segment).decode_utf8().ok()?;
                if segment.is_empty()
                    || segment == "."
                    || segment == ".."
                    || segment.contains(['\\', '\0'])
                    || segment.starts_with('.')
                {
                    return None;
                }
                path.push(segment.as_ref());
                name = Some(segment.into_owned());
            }
        }
        let name = name?;
        let root = self.root.canonicalize().ok()?;
        let real = path.canonicalize().ok()?;
        if !real.starts_with(&root) || !real.is_file() {
            return None;
        }
        let rule_name = name.strip_suffix(".gz").unwrap_or(&name).to_owned();
        if gzip && Path::new(&name).extension().is_none_or(|e| e != "gz") {
            let compressed = PathBuf::from(format!("{}.gz", real.display()));
            if compressed.is_file() {
                return Some(Found {
                    path: compressed,
                    content_type: content_type(&name)?,
                    name: rule_name,
                    gzip: true,
                });
            }
        }
        Some(Found {
            path: real,
            content_type: content_type(&name)?,
            name: rule_name,
            gzip: false,
        })
    }

    /// The SHA-256 of a file's bytes, computed once per version of the file.
    async fn tag(&self, path: &Path, metadata: &std::fs::Metadata, modified: SystemTime) -> Option<String> {
        let key = (
            path.to_path_buf(),
            metadata.dev(),
            metadata.ino(),
            metadata.len(),
            modified,
        );
        if let Some(tag) = self.tags.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return Some(tag.clone());
        }
        let file = path.to_path_buf();
        let tag = tokio::task::spawn_blocking(move || -> std::io::Result<String> {
            let mut hasher = Sha256::new();
            let mut reader = std::fs::File::open(file)?;
            let mut buffer = vec![0; 1 << 16];
            loop {
                let read = reader.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                hasher.update(&buffer[..read]);
            }
            Ok(hex(&hasher.finalize()))
        })
        .await
        .ok()?
        .ok()?;
        let mut tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        if tags.len() > 4096 {
            tags.clear();
        }
        tags.insert(key, tag.clone());
        Some(tag)
    }
}

/// Lower-case hexadecimal, as Kotlin's `readerTag` writes the digest.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|item| {
            let mut parts = item.split(';').map(str::trim);
            parts.next().is_some_and(|coding| coding.eq_ignore_ascii_case("gzip"))
                && parts.all(|p| {
                    !p.strip_prefix("q=")
                        .is_some_and(|q| q.parse::<f32>().is_ok_and(|q| q <= 0.0))
                })
        })
}

/// Whether the client's copy is current: its ETag matches, or, without `If-None-Match`, the file hasn't changed since.
fn not_modified(request: &HeaderMap, tag: Option<&str>, modified: SystemTime) -> bool {
    if let Some(none_match) = request.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) {
        return tag.is_some_and(|tag| {
            none_match
                .split(',')
                .map(str::trim)
                .any(|t| t == "*" || t.trim_start_matches("W/") == format!("\"{tag}\""))
        });
    }
    request
        .get(header::IF_MODIFIED_SINCE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| httpdate::parse_http_date(v).ok())
        .is_some_and(|since| {
            let seconds = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            seconds(modified) <= seconds(since)
        })
}

/// Index, scripts, Wasm and JSON keep fixed names across builds, so clients revalidate them.
fn revalidated(name: &str) -> bool {
    name == "index.html"
        || matches!(
            name.rsplit_once('.').map(|(_, e)| e),
            Some("js" | "wasm" | "json" | "bin" | "mjs")
        )
}

fn cache_control(name: &str) -> &'static str {
    if HASHED.is_match(name) {
        "max-age=31536000, public, immutable"
    } else if revalidated(name) {
        "no-cache"
    } else {
        "max-age=86400, public"
    }
}

/// The types Kotlin's Ktor sends for the files the reader build holds. A name outside this list goes to Kotlin.
fn content_type(name: &str) -> Option<&'static str> {
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    Some(match extension {
        "html" => "text/html; charset=UTF-8",
        "js" | "mjs" => "text/javascript; charset=UTF-8",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml; charset=UTF-8",
        "txt" => "text/plain; charset=UTF-8",
        "png" => "image/png",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "bin" => "application/macbinary",
        "gz" => "application/gzip",
        "symbols" | "frag" | "last_build_id" => "application/octet-stream",
        _ if !name.contains('.') => "application/octet-stream",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_follow_kotlin() {
        assert_eq!(cache_control("index.html"), "no-cache");
        assert_eq!(cache_control("main.dart.wasm"), "no-cache");
        assert_eq!(cache_control("manifest.webmanifest"), "max-age=86400, public");
        assert_eq!(
            cache_control("6c56c39d16176f79727d.wasm"),
            "max-age=31536000, public, immutable"
        );
        assert_eq!(content_type("NOTICES"), Some("application/octet-stream"));
        assert_eq!(content_type("style.css"), None);
    }

    #[test]
    fn gzip_must_be_accepted() {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("br, gzip;q=0"));
        assert!(!accepts_gzip(&headers));
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("deflate, GZIP"));
        assert!(accepts_gzip(&headers));
    }

    #[tokio::test]
    async fn serves_files_and_refuses_to_leave_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("reader");
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::write(root.join("index.html"), "<html>").unwrap();
        std::fs::write(root.join("main.dart.js"), "js").unwrap();
        std::fs::write(root.join("main.dart.js.gz"), "gz").unwrap();
        std::fs::write(folder.path().join("secret.txt"), "no").unwrap();
        let reader = Reader::new(root);
        let plain = HeaderMap::new();
        let index = reader.serve("", &plain).await.unwrap();
        assert_eq!(index.headers()[header::CONTENT_TYPE], "text/html; charset=UTF-8");
        let tag = index.headers()[header::ETAG].clone();
        let mut again = HeaderMap::new();
        again.insert(header::IF_NONE_MATCH, tag);
        assert_eq!(
            reader.serve("index.html", &again).await.map(|r| r.status()),
            Some(StatusCode::NOT_MODIFIED)
        );
        let mut gzip = HeaderMap::new();
        gzip.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
        let compressed = reader.serve("main.dart.js", &gzip).await.unwrap();
        assert_eq!(compressed.headers()[header::CONTENT_ENCODING], "gzip");
        assert_eq!(compressed.headers()[header::CONTENT_LENGTH], "2");
        for odd in [
            "../secret.txt",
            "%2e%2e/secret.txt",
            "assets",
            "assets/",
            "missing.js",
            ".hidden",
            "a//b",
        ] {
            assert!(reader.serve(odd, &plain).await.is_none(), "{odd}");
        }
    }
}
