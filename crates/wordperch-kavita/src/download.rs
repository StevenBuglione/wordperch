//! A book's original file, streamed from Kavita (Kotlin `Kavita.download`, which `Library.acquire` calls through
//! `KavitaLibraryProvider.content`).

use std::path::Path;

use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt as _;

use wordperch_library_protocol::{Call, ContentSink, LibraryFailure};

use crate::catalog::id;
use crate::{Failure, Kavita};

/// The largest original the server keeps (Kotlin `MAX_ORIGINAL_BYTES`), 512 MiB.
pub const MAX_ORIGINAL_BYTES: u64 = 512 * 1024 * 1024;

/// What a download wrote (the library contract's `ContentReceipt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// How many bytes were written.
    pub bytes: u64,
    /// Their SHA-256, lowercase hex.
    pub sha256: String,
    /// The length Kavita declared, when it sent a `Content-Length` Kotlin could read.
    pub declared_bytes: Option<i64>,
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// Kotlin's `headers["Content-Length"]?.toLongOrNull()`.
fn declared_length(response: &reqwest::Response) -> Option<i64> {
    let value = response.headers().get(reqwest::header::CONTENT_LENGTH)?;
    std::str::from_utf8(value.as_bytes()).ok()?.parse().ok()
}

/// How much of a book reaches the sink at a time: Kotlin's 32 KiB buffer.
const BUFFER: usize = 32 * 1024;

/// A file being written, as a sink.
struct FileSink(tokio::fs::File);

impl ContentSink for FileSink {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> Call<'a, ()> {
        Box::pin(async move { self.0.write_all(bytes).await.map_err(|_| LibraryFailure::UNAVAILABLE) })
    }
}

impl Kavita {
    /// Streams the book `chapter` into a new file at `path` (created or emptied), at most `limit` bytes, hashing
    /// what it writes. The caller owns `path` whatever happens, and normally passes a temporary file it renames once
    /// the receipt checks out; [`MAX_ORIGINAL_BYTES`] is the limit the server uses.
    ///
    /// Kavita's whole answer must arrive within the client's 8-second request timeout, as with Kotlin's Ktor client,
    /// whose request timeout runs until the streamed body has been read.
    ///
    /// # Errors
    /// `download_denied` for 401 and 403, `book_not_found` for 404, `upstream_not_found` for an ID Kavita can't have,
    /// `epub_size_limit` past `limit`, `incomplete_epub` for no bytes or fewer or more than `Content-Length` said, and
    /// `upstream_unavailable` for anything else: another status, a failed connection or a file that can't be written.
    pub async fn download(&self, key: &str, chapter: &str, path: &Path, limit: u64) -> Result<Receipt, Failure> {
        let response = self.fetch(key, chapter).await?;
        let file = tokio::fs::File::create(path)
            .await
            .map_err(|_| Failure("upstream_unavailable"))?;
        let mut sink = FileSink(file);
        let receipt = pump(response, limit, &mut sink).await?;
        sink.0.flush().await.map_err(|_| Failure("upstream_unavailable"))?;
        Ok(receipt)
    }

    /// Streams the book `chapter` into `sink`, at most `limit` bytes, in writes of at most 32 KiB, and reports the
    /// SHA-256 of exactly what it wrote (`Kavita.download` with a `ContentSink`, `KavitaLibraryProvider.content`).
    ///
    /// # Errors
    /// As [`Kavita::download`]; a sink that refuses a write is `upstream_unavailable`, as in Kotlin.
    pub async fn stream(
        &self,
        key: &str,
        chapter: &str,
        limit: u64,
        sink: &mut dyn ContentSink,
    ) -> Result<Receipt, Failure> {
        let response = self.fetch(key, chapter).await?;
        pump(response, limit, sink).await
    }

    /// Asks Kavita for the book, with Kotlin's statuses for a download.
    async fn fetch(&self, key: &str, chapter: &str) -> Result<reqwest::Response, Failure> {
        let chapter = id(chapter)?;
        let url = format!("{}?chapterId={chapter}", self.endpoint("Download/chapter"));
        let response = self
            .http
            .get(url)
            .header("x-api-key", key)
            .send()
            .await
            .map_err(|_| Failure("upstream_unavailable"))?;
        match response.status() {
            StatusCode::OK => Ok(response),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Failure("download_denied")),
            StatusCode::NOT_FOUND => Err(Failure("book_not_found")),
            _ => Err(Failure("upstream_unavailable")),
        }
    }
}

/// Copies the answer's body into `sink`, hashing it, and checks its length against `limit` and `Content-Length`.
async fn pump(mut response: reqwest::Response, limit: u64, sink: &mut dyn ContentSink) -> Result<Receipt, Failure> {
    let declared_bytes = declared_length(&response);
    let mut digest = Sha256::new();
    let mut total: u64 = 0;
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure("upstream_unavailable"))? {
        for part in chunk.chunks(BUFFER) {
            total += part.len() as u64;
            if total > limit {
                return Err(Failure("epub_size_limit"));
            }
            digest.update(part);
            sink.write(part).await.map_err(|_| Failure("upstream_unavailable"))?;
        }
    }
    if total == 0 || declared_bytes.is_some_and(|declared| u64::try_from(declared) != Ok(total)) {
        return Err(Failure("incomplete_epub"));
    }
    Ok(Receipt {
        bytes: total,
        sha256: hex(&digest.finalize()),
        declared_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt as _;
    use tokio::net::TcpListener;

    /// A stand-in Kavita that answers one request with `head` and `body`, and hands back the request it got.
    async fn stand_in(head: &'static str, body: Vec<u8>) -> (Kavita, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
            }
            socket.write_all(head.as_bytes()).await.unwrap();
            // A peer that already went away (a refused download) is no failure of the stand-in.
            let _ = socket.write_all(&body).await;
            let _ = socket.shutdown().await;
            String::from_utf8_lossy(&request).into_owned()
        });
        (Kavita::new(&base, None).unwrap(), server)
    }

    fn ok(length: Option<usize>) -> String {
        let length = length.map_or_else(String::new, |n| format!("Content-Length: {n}\r\n"));
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/epub+zip\r\n{length}Connection: close\r\n\r\n")
    }

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    #[tokio::test]
    async fn streams_the_book_to_the_file_and_hashes_it() {
        let body = b"PK\x03\x04 a synthetic book".repeat(5000);
        let (kavita, server) = stand_in(leak(ok(Some(body.len()))), body.clone()).await;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.part");
        let receipt = kavita
            .download("key-12345", "42", &path, MAX_ORIGINAL_BYTES)
            .await
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert_eq!(receipt.bytes, body.len() as u64);
        assert_eq!(receipt.declared_bytes, Some(i64::try_from(body.len()).unwrap()));
        let expected = hex(&Sha256::digest(&body));
        assert_eq!(receipt.sha256, expected);
        let request = server.await.unwrap();
        assert!(
            request.starts_with("GET /api/Download/chapter?chapterId=42 HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            request.to_ascii_lowercase().contains("x-api-key: key-12345\r\n"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn a_body_without_a_length_is_kept() {
        let (kavita, _server) = stand_in(leak(ok(None)), b"chunked or closed".to_vec()).await;
        let dir = tempfile::tempdir().unwrap();
        let receipt = kavita
            .download("key-12345", "7", &dir.path().join("b"), 100)
            .await
            .unwrap();
        assert_eq!((receipt.bytes, receipt.declared_bytes), (17, None));
    }

    async fn failure(head: &'static str, body: &[u8], chapter: &str, limit: u64) -> Failure {
        let (kavita, _server) = stand_in(head, body.to_vec()).await;
        let dir = tempfile::tempdir().unwrap();
        kavita
            .download("key-12345", chapter, &dir.path().join("b"), limit)
            .await
            .unwrap_err()
    }

    #[tokio::test]
    async fn statuses_map_as_kotlins_do() {
        for (status, code) in [
            ("401 Unauthorized", "download_denied"),
            ("403 Forbidden", "download_denied"),
            ("404 Not Found", "book_not_found"),
            ("500 Internal Server Error", "upstream_unavailable"),
            ("204 No Content", "upstream_unavailable"),
            ("302 Found", "upstream_unavailable"),
        ] {
            let head = leak(format!(
                "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            ));
            assert_eq!(failure(head, b"", "9", 100).await, Failure(code), "{status}");
        }
    }

    #[tokio::test]
    async fn a_book_past_the_limit_is_refused() {
        assert_eq!(
            failure(leak(ok(Some(101))), &[7; 101], "9", 100).await,
            Failure("epub_size_limit")
        );
        assert_eq!(
            failure(leak(ok(None)), &[7; 101], "9", 100).await,
            Failure("epub_size_limit")
        );
    }

    #[tokio::test]
    async fn an_empty_or_short_book_is_incomplete() {
        assert_eq!(
            failure(leak(ok(Some(0))), b"", "9", 100).await,
            Failure("incomplete_epub")
        );
        assert_eq!(failure(leak(ok(None)), b"", "9", 100).await, Failure("incomplete_epub"));
        // Fewer bytes than declared, then the connection closes: Kotlin sees a short body, not a transport error.
        let short = failure(leak(ok(Some(50))), &[1; 20], "9", 100).await;
        assert!(
            short == Failure("incomplete_epub") || short == Failure("upstream_unavailable"),
            "{short:?}"
        );
    }

    #[tokio::test]
    async fn an_id_kavita_cannot_have_is_not_asked_for() {
        let kavita = Kavita::new("http://127.0.0.1:9", None).unwrap();
        let dir = tempfile::tempdir().unwrap();
        for chapter in ["0", "-1", "x", "", "99999999999"] {
            let result = kavita.download("key-12345", chapter, &dir.path().join("b"), 100).await;
            assert_eq!(result, Err(Failure("upstream_not_found")), "{chapter:?}");
        }
    }

    #[tokio::test]
    async fn an_unreachable_kavita_is_unavailable() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let dir = tempfile::tempdir().unwrap();
        let result = Kavita::new(&base, None)
            .unwrap()
            .download("key-12345", "3", &dir.path().join("b"), 100)
            .await;
        assert_eq!(result, Err(Failure("upstream_unavailable")));
    }
}
