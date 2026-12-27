use base64::Engine as _;
use reqwest::{Client, Method, Response, Url};
use rustls::pki_types::{CertificateDer, pem::PemObject as _};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc};
use wordperch_library_provider_api::{ContentReceipt, LibraryFailure as Failure, Placed, Span};
use zeroize::Zeroizing;

const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_IMAGE: usize = 2 * 1024 * 1024;
const MAX_REQUESTS: u8 = 32;
pub(super) static CAPACITY: Semaphore = Semaphore::const_new(24);

#[derive(Clone)]
pub(crate) struct Remote {
    client: Client,
    base: Url,
    writable: bool,
    queries: Arc<[String]>,
    approved: Arc<dyn Fn() -> bool + Send + Sync>,
}

#[derive(Clone, Copy)]
pub(super) enum Permit<'a> {
    Read,
    Modify,
    Content(&'a str, u64),
    Part(&'a str, Span),
}

pub(super) struct Request {
    remote: Remote,
    key: Zeroizing<String>,
    book: Option<String>,
    limit: u64,
    span: Option<Span>,
    writes: bool,
    calls: u8,
    received: usize,
    pub(super) delivered: Option<ContentReceipt>,
    pub(super) placed: Option<Placed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    path: String,
    #[serde(default)]
    body: Option<Value>,
    #[serde(default)]
    bearer: bool,
    #[serde(default)]
    book: Option<String>,
}

static PUBLIC_ROOTS: LazyLock<Arc<rustls::RootCertStore>> = LazyLock::new(|| {
    Arc::new(rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    })
});

fn with_own(authority: &Path) -> Option<rustls::RootCertStore> {
    let pem = std::fs::read(authority).ok()?;
    let certs = CertificateDer::pem_slice_iter(&pem)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if certs.is_empty() {
        return None;
    }
    let mut roots = rustls::RootCertStore::clone(&PUBLIC_ROOTS);
    for cert in certs {
        roots.add(cert).ok()?;
    }
    Some(roots)
}

impl Remote {
    pub(crate) fn new(
        base: &str,
        ca: Option<&Path>,
        writable: bool,
        approved: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Option<Self> {
        let base = Url::parse(&format!("{}/", base.trim_end_matches('/'))).ok()?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return None;
        }
        let roots = match ca {
            Some(path) => Arc::new(with_own(path)?),
            None => Arc::clone(&PUBLIC_ROOTS),
        };
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(crate::http::ring()))
            .with_safe_default_protocol_versions()
            .ok()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let client = Client::builder()
            .tls_backend_preconfigured(tls)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(180))
            .build()
            .ok()?;
        Some(Self {
            client,
            base,
            writable,
            queries: Arc::default(),
            approved,
        })
    }
    pub(crate) fn with_queries(mut self, queries: Vec<String>) -> Self {
        self.queries = queries.into();
        self
    }
    pub(super) fn request(&self, key: &str, action: Permit<'_>) -> Result<Request, Failure> {
        if !(self.approved)() {
            return Err(Failure::UNAVAILABLE);
        }
        if key.is_empty() || key.len() > 8192 {
            return Err(Failure::KEY_REJECTED);
        }
        let (book, limit, span) = match action {
            Permit::Content(b, n) => (Some(b.to_owned()), n, None),
            Permit::Part(b, span) => (Some(b.to_owned()), span.most(), Some(span)),
            Permit::Read | Permit::Modify => (None, 0, None),
        };
        Ok(Request {
            remote: self.clone(),
            key: Zeroizing::new(key.to_owned()),
            book,
            limit,
            span,
            writes: self.writable && matches!(action, Permit::Modify),
            calls: 0,
            received: 0,
            delivered: None,
            placed: None,
        })
    }
}

impl Request {
    fn destination(&self, path: &str) -> Result<Url, Failure> {
        let base = &self.remote.base;
        let lower = path.to_ascii_lowercase();
        if path.len() > 4096
            || path.starts_with('/')
            || path.contains(['\\', '#'])
            || path.chars().any(char::is_control)
            || ["%2e", "%2f", "%5c", "%25"]
                .iter()
                .any(|s| lower.split('?').next().is_some_and(|p| p.contains(s)))
            || path.split('/').any(|part| matches!(part, "." | ".."))
            || path.split('/').next().is_some_and(|p| p.contains(':'))
        {
            return Err(Failure::ACCESS_DENIED);
        }
        let url = base.join(path).map_err(|_| Failure::CONTRACT)?;
        if url.origin() != base.origin()
            || !url.path().starts_with(base.path())
            || url.password().is_some()
            || !url.username().is_empty()
        {
            return Err(Failure::ACCESS_DENIED);
        }
        Ok(url)
    }
    async fn send(&self, method: Method, query: Query, span: Option<Span>) -> Result<Response, Failure> {
        let dest = self.destination(&query.path)?;
        let mut request = self.remote.client.request(method, dest);
        request = if query.bearer {
            request.bearer_auth(self.key.as_str())
        } else {
            let mut header = reqwest::header::HeaderValue::from_str(&self.key).map_err(|_| Failure::KEY_REJECTED)?;
            header.set_sensitive(true);
            request.header("X-Api-Key", header)
        };
        if let Some(span) = span {
            request = request.header(reqwest::header::RANGE, span.asked());
        }
        if let Some(body) = query.body {
            request = request.json(&body);
        }
        let result = request.send().await.map_err(|e| transport(&e))?;
        match result.status().as_u16() {
            200..=299 => Ok(result),
            300..=399 => Err(Failure::REDIRECT_DENIED),
            401 => Err(Failure::KEY_REJECTED),
            403 => Err(Failure::ACCESS_DENIED),
            404 => Err(Failure::NOT_FOUND),
            408 | 429 | 500..=599 => Err(Failure::UNAVAILABLE),
            _ => Err(Failure::CONTRACT),
        }
    }
    pub(super) async fn execute(
        &mut self,
        op: &str,
        input: &str,
        sink: Option<&mpsc::Sender<Vec<u8>>>,
    ) -> Result<String, Failure> {
        if !(self.remote.approved)() {
            return Err(Failure::ACCESS_DENIED);
        }
        if self.calls >= MAX_REQUESTS || input.len() > 128 * 1024 || self.delivered.is_some() {
            return Err(Failure::CONTRACT);
        }
        self.calls += 1;
        let query = instruction(op, input)?;
        let method = match op {
            "put" if self.writes => Method::PUT,
            "delete" if self.writes => Method::DELETE,
            "post" if self.writes => Method::POST,
            "query" | "lookup"
                if query
                    .path
                    .split('?')
                    .next()
                    .is_some_and(|p| self.remote.queries.iter().any(|q| q == p)) =>
            {
                Method::POST
            }
            "get" | "account" | "installation" | "series" | "sections" | "collections" | "cover" | "position"
            | "image" => Method::GET,
            "download" | "file" if self.book.is_some() && query.book == self.book => Method::GET,
            _ => return Err(Failure::ACCESS_DENIED),
        };
        if method == Method::GET && query.body.is_some() {
            return Err(Failure::ACCESS_DENIED);
        }
        let whole = matches!(op, "download" | "file");
        let span = self.span.filter(|_| whole);
        let response = self.send(method, query, span).await?;
        if whole {
            if let Some(span) = span {
                self.placed = Some(placed(&response, span)?);
            }
            let receipt = forward(
                response,
                self.limit,
                sink.ok_or(Failure::ACCESS_DENIED)?,
                self.remote.approved.as_ref(),
            )
            .await?;
            let value = json!({"size":receipt.bytes,"sha256":receipt.sha256,"declared":receipt.declared_bytes});
            self.delivered = Some(receipt);
            return Ok(value.to_string());
        }
        self.decode(op, response).await
    }
    async fn decode(&mut self, op: &str, mut response: Response) -> Result<String, Failure> {
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Failure::INCOMPLETE)? {
            self.received = self.received.saturating_add(chunk.len());
            if op == "image" && bytes.len().saturating_add(chunk.len()) > MAX_IMAGE {
                return Err(Failure::NOT_FOUND);
            }
            if self.received > MAX_JSON {
                return Err(Failure::TOO_LARGE);
            }
            bytes.extend_from_slice(&chunk);
        }
        if op == "image" {
            let mime = response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .and_then(|t| t.split(';').next())
                .unwrap_or_default();
            if bytes.is_empty() || !matches!(mime, "image/png" | "image/jpeg" | "image/webp" | "image/gif") {
                return Err(Failure::NOT_FOUND);
            }
            return Ok(json!({"mime":mime,"data":base64::engine::general_purpose::STANDARD.encode(bytes)}).to_string());
        }
        if bytes.is_empty()
            || (self.writes
                && response
                    .headers()
                    .get("content-type")
                    .and_then(|h| h.to_str().ok())
                    .is_some_and(|v| v.split(';').next() == Some("text/plain")))
        {
            return Ok("null".into());
        }
        let mut data: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::CONTRACT)?;
        if op == "query" {
            let page = response
                .headers()
                .get("Pagination")
                .map(|h| serde_json::from_slice::<Value>(h.as_bytes()))
                .transpose()
                .map_err(|_| Failure::CONTRACT)?;
            data = json!({"data":data,"pagination":page});
        }
        redact(&mut data);
        if exposed(&data, &self.key) {
            return Err(Failure::CONTRACT);
        }
        Ok(data.to_string())
    }
}

fn placed(response: &Response, span: Span) -> Result<Placed, Failure> {
    let said = response
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|said| said.to_str().ok())
        .and_then(Placed::read)
        .filter(|placed| response.status() == reqwest::StatusCode::PARTIAL_CONTENT && placed.answers(span));
    said.ok_or(Failure::UNSUPPORTED)
}

fn redact(value: &mut Value) {
    match value {
        Value::Object(fields) => fields.retain(|name, child| {
            if matches!(
                name.to_ascii_lowercase().as_str(),
                "apikey" | "api_key" | "authkey" | "authkeys" | "token" | "refreshtoken" | "password" | "accesstoken"
            ) {
                return false;
            }
            redact(child);
            true
        }),
        Value::Array(rows) => {
            for row in rows {
                redact(row);
            }
        }
        Value::Null | Value::Number(_) | Value::Bool(_) | Value::String(_) => {}
    }
}
fn exposed(value: &Value, key: &str) -> bool {
    match value {
        Value::String(s) => s.contains(key),
        Value::Array(a) => a.iter().any(|v| exposed(v, key)),
        Value::Object(o) => o.iter().any(|(k, v)| k.contains(key) || exposed(v, key)),
        Value::Null | Value::Number(_) | Value::Bool(_) => false,
    }
}

fn instruction(op: &str, input: &str) -> Result<Query, Failure> {
    if matches!(
        op,
        "query" | "lookup" | "get" | "put" | "post" | "delete" | "image" | "download"
    ) {
        return serde_json::from_str(input).map_err(|_| Failure::CONTRACT);
    }
    let args: Value = serde_json::from_str(input).map_err(|_| Failure::CONTRACT)?;
    let mut path = match op {
        "installation" | "account" | "series" | "sections" | "collections" | "position" | "file" | "cover" => {
            format!("library/v1/{op}")
        }
        _ => return Err(Failure::UNSUPPORTED),
    };
    let book = args.get("book").and_then(Value::as_str).map(str::to_owned);
    if let Some(id) = book.as_deref().or_else(|| args.get("series").and_then(Value::as_str)) {
        if !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(Failure::CONTRACT);
        }
        path.push('/');
        path.push_str(id);
    }
    Ok(Query {
        path,
        body: None,
        bearer: false,
        book,
    })
}

async fn forward(
    mut response: Response,
    limit: u64,
    sink: &mpsc::Sender<Vec<u8>>,
    approved: &(dyn Fn() -> bool + Send + Sync),
) -> Result<ContentReceipt, Failure> {
    let declared = response.content_length();
    if declared.is_some_and(|n| n > limit) {
        return Err(Failure::TOO_LARGE);
    }
    let mut sha = Sha256::new();
    let mut bytes = 0_u64;
    let mut next_check = 0;
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::INCOMPLETE)? {
        bytes = bytes.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if bytes > limit {
            return Err(Failure::TOO_LARGE);
        }
        if bytes >= next_check {
            if !approved() {
                return Err(Failure::ACCESS_DENIED);
            }
            next_check = bytes.saturating_add(1024 * 1024);
        }
        sha.update(&chunk);
        for block in chunk.chunks(65536) {
            sink.send(block.to_vec()).await.map_err(|_| Failure::UNAVAILABLE)?;
        }
    }
    if !approved() {
        return Err(Failure::ACCESS_DENIED);
    }
    if bytes == 0 || declared.is_some_and(|n| n != bytes) {
        return Err(Failure::INCOMPLETE);
    }
    Ok(ContentReceipt {
        bytes,
        sha256: wordperch_crypto::tokens::to_hex(&sha.finalize()),
        declared_bytes: declared.and_then(|n| i64::try_from(n).ok()),
    })
}

#[cfg(test)]
mod tests;

fn transport(error: &(dyn std::error::Error + 'static)) -> Failure {
    let mut source = Some(error);
    while let Some(e) = source {
        if e.downcast_ref::<rustls::Error>().is_some() {
            return Failure::TLS_ERROR;
        }
        if e.to_string().contains("dns error") {
            return Failure::DNS_ERROR;
        }
        source = match e.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref) {
            Some(wrapped) => {
                let wrapped: &(dyn std::error::Error + 'static) = wrapped;
                Some(wrapped)
            }
            None => e.source(),
        };
    }
    Failure::UNAVAILABLE
}
