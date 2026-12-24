use std::collections::HashMap;
use std::io::Read as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use regex::Regex;
use sha2::{Digest as _, Sha256};
use tokio_util::io::ReaderStream;

static HASHED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]{16,}\.[a-z0-9.]+$").unwrap_or_else(|_| unreachable!()));

static LETTERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^letters/[0-9a-f]{16}/[A-Za-z0-9_./-]+$").unwrap_or_else(|_| unreachable!()));

type Tags = HashMap<(PathBuf, u64, u64, u64, SystemTime), String>;

pub fn require_client(web: &Path, voice_trial: bool) -> Result<(), &'static str> {
    let present = |name: &str| std::fs::metadata(web.join(name)).is_ok_and(|m| m.is_file() && m.len() > 0);
    let page = if present("index.html") {
        std::fs::read(web.join("index.html"))
            .map_or_else(|_| String::new(), |b| String::from_utf8_lossy(&b).into_owned())
    } else {
        String::new()
    };
    if page.contains("flutter_bootstrap.js") {
        let reader = page.contains("wordperch-flutter-reader");
        let lab = page.contains("wordperch-flutter-voice-lab");
        let assets = [
            "flutter_bootstrap.js",
            "main.dart.js",
            "canvaskit/canvaskit.js",
            "assets/AssetManifest.bin.json",
            "assets/FontManifest.json",
        ];
        return (lab == voice_trial
            && reader != lab
            && !page.contains("wordperch.js")
            && assets.into_iter().all(present)
            && wasm_module(&web.join("canvaskit/canvaskit.wasm")))
        .then_some(())
        .ok_or("Build the WordPerch reader with tools/dev/flutter-reader. The Playground is not a reader bundle.");
    }
    let modules: Vec<PathBuf> = std::fs::read_dir(web).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "wasm"))
                .collect()
        },
    );
    (["wordperch.js", "sw.js"]
        .into_iter()
        .all(|f| page.contains(f) && present(f))
        && !modules.is_empty()
        && modules.iter().all(|m| wasm_module(m)))
    .then_some(())
    .ok_or(
        "Build with tools/dev/flutter-reader and set WORDPERCH_WEB_DIR to apps/flutter/build/reader, or restore a \
         verified rollback bundle.",
    )
}

fn wasm_module(path: &Path) -> bool {
    let mut head = [0_u8; 8];
    path.is_file()
        && std::fs::File::open(path).is_ok_and(|mut f| f.read_exact(&mut head).is_ok())
        && head == [0, 97, 115, 109, 1, 0, 0, 0]
}

#[derive(Debug)]
pub(crate) struct Reader {
    root: PathBuf,
    tags: Mutex<Tags>,
}

struct Found {
    path: PathBuf,
    name: String,
    content_type: String,
    gzip: bool,
}

impl Reader {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            tags: Mutex::default(),
        }
    }

    pub(crate) async fn serve(&self, relative: &str, request: &HeaderMap) -> Option<Response> {
        let found = self.find(relative, accepts_gzip(request))?;
        let metadata = tokio::fs::metadata(&found.path).await.ok()?;
        let modified = metadata.modified().ok()?;
        let lasting = HASHED.is_match(&found.name) || LETTERS.is_match(relative);
        let tag = if lasting || !revalidated(&found.name) {
            None
        } else {
            Some(self.tag(&found.path, &metadata, modified).await?)
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(cache_control(&found.name, lasting)),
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
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(&found.content_type).ok()?);
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(metadata.len()));
        let file = tokio::fs::File::open(&found.path).await.ok()?;
        Some((StatusCode::OK, headers, Body::from_stream(ReaderStream::new(file))).into_response())
    }

    fn find(&self, relative: &str, gzip: bool) -> Option<Found> {
        let mut parts: Vec<String> = Vec::new();
        for segment in relative.split('/').filter(|s| !s.is_empty()) {
            walk(&mut parts, &crate::api::decoded_segment(segment))?;
        }
        let mut path = parts.iter().fold(self.root.clone(), |path, part| path.join(part));
        let mut name = parts.last().cloned().unwrap_or_default();
        if path.is_dir() {
            path.push("index.html");
            "index.html".clone_into(&mut name);
        }
        let root = self.root.canonicalize().ok()?;
        let inside = |file: &Path| {
            file.canonicalize()
                .is_ok_and(|real| real.starts_with(&root) && real.is_file())
        };
        let rule_name = name.strip_suffix(".gz").unwrap_or(&name).to_owned();
        let compressed = PathBuf::from(format!("{}.gz", path.display()));
        let gzip = gzip && inside(&compressed);
        if !gzip && !inside(&path) {
            return None;
        }
        Some(Found {
            path: if gzip { compressed } else { path },
            content_type: content_type(&name),
            name: rule_name,
            gzip,
        })
    }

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
        let tag = tokio::task::spawn_blocking(move || digest(&file)).await.ok()?.ok()?;
        let mut tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        if tags.len() > 4096 {
            tags.clear();
        }
        tags.insert(key, tag.clone());
        Some(tag)
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(crate) fn accepts_gzip(headers: &HeaderMap) -> bool {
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

fn revalidated(name: &str) -> bool {
    name == "index.html"
        || matches!(
            name.rsplit_once('.').map(|(_, e)| e),
            Some("js" | "wasm" | "json" | "bin" | "mjs")
        )
}

fn cache_control(name: &str, lasting: bool) -> &'static str {
    if lasting {
        "max-age=31536000, public, immutable"
    } else if revalidated(name) {
        "no-cache"
    } else {
        "max-age=86400, public"
    }
}

fn content_type(name: &str) -> String {
    match name.rsplit_once('.').map(|(_, e)| e) {
        Some("wasm") => "application/wasm".to_owned(),
        Some("webmanifest") => "application/manifest+json".to_owned(),
        _ => crate::mimes::for_file(name),
    }
}

fn walk(parts: &mut Vec<String>, decoded: &str) -> Option<()> {
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ if part.contains('\0') => return None,
            _ => parts.push(part.to_owned()),
        }
    }
    Some(())
}

fn digest(file: &Path) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut reader = std::fs::File::open(file)?;
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(buffer.get(..read).ok_or(std::io::ErrorKind::UnexpectedEof)?);
    }
    Ok(hex(&hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caching_and_types_follow_the_rules() {
        let once = |name| cache_control(name, HASHED.is_match(name));
        assert_eq!(once("index.html"), "no-cache");
        assert_eq!(once("main.dart.wasm"), "no-cache");
        assert_eq!(once("manifest.webmanifest"), "max-age=86400, public");
        assert_eq!(
            once("6c56c39d16176f79727d.wasm"),
            "max-age=31536000, public, immutable"
        );
        assert_eq!(content_type("NOTICES"), "application/octet-stream");
        assert_eq!(content_type("main.dart.wasm"), "application/wasm");
        assert_eq!(content_type("style.css"), "text/css; charset=UTF-8");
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

    #[tokio::test]
    async fn a_letter_file_is_kept_for_good_only_in_a_folder_named_after_its_contents() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let reader = Reader::new(root.to_owned());
        let plain = HeaderMap::new();
        for (path, kept) in [
            (
                "letters/0123456789abcdef/notosansjp/v56/a_-B.7.woff2",
                "max-age=31536000, public, immutable",
            ),
            ("letters/latest/notosansjp/v56/a_-B.7.woff2", "max-age=86400, public"),
        ] {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), "letters").unwrap();
            let sent = reader.serve(path, &plain).await.unwrap();
            assert_eq!(sent.headers()[header::CACHE_CONTROL], kept, "{path}");
            assert_eq!(sent.headers()[header::CONTENT_TYPE], "font/woff2");
        }
    }

    const MODULE: [u8; 8] = [0, 97, 115, 109, 1, 0, 0, 0];

    #[test]
    fn startup_rejects_legacy_or_incomplete_web_bundles() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        std::fs::write(root.join("index.html"), "<script src='assets/main.js'></script>").unwrap();
        let message = require_client(root, false).unwrap_err();
        assert!(message.contains("tools/dev/flutter-reader") && message.contains("apps/flutter/build/reader"));
        std::fs::write(
            root.join("index.html"),
            "<script src='wordperch.js'></script><!-- sw.js -->",
        )
        .unwrap();
        std::fs::write(root.join("wordperch.js"), "// loader").unwrap();
        std::fs::write(root.join("sw.js"), "// worker").unwrap();
        assert!(require_client(root, false).is_err());
        std::fs::write(root.join("app.wasm"), "broken").unwrap();
        assert!(require_client(root, false).is_err());
        std::fs::write(root.join("app.wasm"), MODULE).unwrap();
        assert_eq!(require_client(root, false), Ok(()));
    }

    #[test]
    fn rejects_playground_and_incomplete_flutter_builds() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let script = "<script src='flutter_bootstrap.js'></script>";
        std::fs::write(root.join("index.html"), script).unwrap();
        for asset in [
            "flutter_bootstrap.js",
            "main.dart.js",
            "canvaskit/canvaskit.js",
            "assets/AssetManifest.bin.json",
            "assets/FontManifest.json",
        ] {
            std::fs::create_dir_all(root.join(asset).parent().unwrap()).unwrap();
            std::fs::write(root.join(asset), "{}").unwrap();
        }
        let module = root.join("canvaskit/canvaskit.wasm");
        std::fs::write(&module, MODULE).unwrap();
        assert!(require_client(root, false).is_err());
        let reader = "<meta name='wordperch-flutter-reader'>";
        let lab = "<meta name='wordperch-flutter-voice-lab'>";
        std::fs::write(root.join("index.html"), format!("{lab}{script}")).unwrap();
        assert_eq!(require_client(root, true), Ok(()));
        assert!(require_client(root, false).is_err());
        std::fs::write(root.join("index.html"), format!("{reader}{lab}{script}")).unwrap();
        assert!(require_client(root, false).is_err());
        assert!(require_client(root, true).is_err());
        std::fs::write(root.join("index.html"), format!("{reader}{script}")).unwrap();
        assert_eq!(require_client(root, false), Ok(()));
        assert!(require_client(root, true).is_err());
        std::fs::write(&module, "invalid").unwrap();
        assert!(require_client(root, false).is_err());
    }

    #[tokio::test]
    async fn paths_resolve_inside_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("reader");
        std::fs::create_dir_all(root.join("assets/fonts")).unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("index.html"), "<html>").unwrap();
        std::fs::write(root.join("docs/index.html.gz"), "gz").unwrap();
        std::fs::write(root.join("only.js.gz"), "gz").unwrap();
        std::fs::write(root.join(".last_build_id"), "id").unwrap();
        std::fs::write(root.join("notes.unknown"), "?").unwrap();
        let reader = Reader::new(root);
        let (plain, mut gzip) = (HeaderMap::new(), HeaderMap::new());
        gzip.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
        let kind = |reply: &Response| reply.headers()[header::CONTENT_TYPE].to_str().unwrap().to_owned();
        for index in [
            "./index.html",
            "assets/../index.html",
            "../index.html",
            "%2E%2E/index.html",
            "",
            ".",
        ] {
            let reply = reader.serve(index, &plain).await.expect(index);
            assert_eq!(kind(&reply), "text/html; charset=UTF-8", "{index}");
        }
        for missing in [
            "assets",
            "assets/",
            "assets%2Ffonts",
            "docs",
            "only.js",
            "index.html%00",
            "%00",
        ] {
            assert!(reader.serve(missing, &plain).await.is_none(), "{missing}");
        }
        assert_eq!(
            reader.serve("docs/", &gzip).await.unwrap().headers()[header::CONTENT_ENCODING],
            "gzip"
        );
        assert_eq!(
            reader.serve("only.js", &gzip).await.unwrap().headers()[header::CONTENT_ENCODING],
            "gzip"
        );
        let dotfile = reader.serve(".last_build_id", &plain).await.unwrap();
        assert_eq!(kind(&dotfile), "application/octet-stream");
        assert_eq!(dotfile.headers()[header::CACHE_CONTROL], "max-age=86400, public");
        assert_eq!(
            kind(&reader.serve("notes.unknown", &plain).await.unwrap()),
            "application/octet-stream"
        );
    }
}
