use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use tokio::task::JoinHandle;

mod check;
mod disk;
mod reply;

pub use check::{KEY_ID, REGION, SECRET};
use disk::Disk;
pub use disk::Kept;
use reply::{refusal, xml};

pub const BUCKET: &str = "synthetic-backups";
const LARGEST: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub method: String,
    pub name: String,
    pub query: Vec<(String, String)>,
    pub size: usize,
}

impl Seen {
    pub fn asks(&self, wanted: &str) -> Option<&str> {
        let found = self.query.iter().find(|(name, _)| name == wanted);
        found.map(|(_, value)| value.as_str())
    }

    pub fn writes(&self) -> bool {
        matches!(self.method.as_str(), "PUT" | "POST")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    KeyRefused,
    Full,
    Busy,
    Broken,
    Cut,
    Silent,
    KeptButUnanswered,
}

type Mood = Box<dyn FnMut(&Seen) -> Option<Trouble> + Send>;

struct Inner {
    disk: Disk,
    mood: Mutex<Mood>,
    seen: Mutex<Vec<Seen>>,
}

#[derive(Clone)]
pub struct S3 {
    address: String,
    inner: Arc<Inner>,
    _serving: Arc<Serving>,
}

struct Serving(JoinHandle<()>);

impl Drop for Serving {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl fmt::Debug for S3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl S3 {
    pub async fn start(folder: &Path) -> std::io::Result<Self> {
        let inner = Arc::new(Inner {
            disk: Disk::new(folder)?,
            mood: Mutex::new(Box::new(|_| None)),
            seen: Mutex::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let app = Router::new().fallback(serve).with_state(Arc::clone(&inner));
        let serving = tokio::spawn(async move {
            drop(axum::serve(listener, app).await);
        });
        Ok(Self {
            address,
            inner,
            _serving: Arc::new(Serving(serving)),
        })
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn suffers(&self, mood: impl FnMut(&Seen) -> Option<Trouble> + Send + 'static) {
        *lock(&self.inner.mood) = Box::new(mood);
    }

    pub fn recovers(&self) {
        self.suffers(|_| None);
    }

    pub fn seen(&self) -> Vec<Seen> {
        std::mem::take(&mut *lock(&self.inner.seen))
    }

    pub fn files(&self) -> Vec<Kept> {
        self.inner.disk.files("")
    }

    pub fn names(&self) -> Vec<String> {
        self.files().into_iter().map(|file| file.name).collect()
    }

    pub fn uploads(&self) -> Vec<String> {
        self.inner.disk.uploads("").into_iter().map(|(name, _)| name).collect()
    }

    pub fn keep(&self, name: &str, bytes: &[u8]) {
        self.inner.disk.keep(name, bytes);
    }

    pub fn bytes(&self, name: &str) -> Vec<u8> {
        self.inner.disk.read(name, 0, u64::MAX).unwrap_or_default()
    }

    pub fn remove(&self, name: &str) {
        self.inner.disk.remove(name);
    }
}

async fn serve(State(inner): State<Arc<Inner>>, request: Request) -> Response {
    let (head, body) = request.into_parts();
    let Ok(body) = to_bytes(body, LARGEST).await else {
        return refusal(StatusCode::BAD_REQUEST, "IncompleteBody");
    };
    if let Err(code) = check::signed(&head, &body) {
        return refusal(StatusCode::FORBIDDEN, code);
    }
    let path = head.uri.path().trim_start_matches('/');
    let (bucket, name) = path.split_once('/').unwrap_or((path, ""));
    if bucket != BUCKET {
        return refusal(StatusCode::NOT_FOUND, "NoSuchBucket");
    }
    let seen = Seen {
        method: head.method.to_string(),
        name: name.to_owned(),
        query: check::query(head.uri.query().unwrap_or_default()),
        size: body.len(),
    };
    let trouble = (lock(&inner.mood))(&seen);
    lock(&inner.seen).push(seen.clone());
    let range = head
        .headers
        .get("range")
        .and_then(|value| value.to_str().ok()?.parse().ok());
    match trouble {
        None => inner.answer(&seen, &body, range),
        Some(Trouble::KeyRefused) => refusal(StatusCode::FORBIDDEN, "InvalidAccessKeyId"),
        Some(Trouble::Full) => refusal(StatusCode::FORBIDDEN, "QuotaExceeded"),
        Some(Trouble::Busy) => refusal(StatusCode::SERVICE_UNAVAILABLE, "SlowDown"),
        Some(Trouble::Broken) => refusal(StatusCode::INTERNAL_SERVER_ERROR, "InternalError"),
        Some(Trouble::Cut) => {
            let broken = futures_util::stream::iter([Err::<Vec<u8>, _>(std::io::Error::other("cut"))]);
            Response::new(Body::from_stream(broken))
        }
        Some(Trouble::Silent) => std::future::pending().await,
        Some(Trouble::KeptButUnanswered) => {
            drop(inner.answer(&seen, &body, range));
            refusal(StatusCode::INTERNAL_SERVER_ERROR, "InternalError")
        }
    }
}

struct Range(u64, u64);

impl std::str::FromStr for Range {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (from, to) = text
            .strip_prefix("bytes=")
            .and_then(|rest| rest.split_once('-'))
            .ok_or(())?;
        let (from, to): (u64, u64) = (from.parse().map_err(|_| ())?, to.parse().map_err(|_| ())?);
        Ok(Self(from, to.checked_sub(from).ok_or(())? + 1))
    }
}

impl Inner {
    fn answer(&self, seen: &Seen, body: &[u8], range: Option<Range>) -> Response {
        let upload = seen.asks("uploadId");
        match (seen.method.as_str(), upload) {
            ("GET", _) if seen.name.is_empty() && seen.asks("uploads").is_some() => self.open(seen),
            ("GET", _) if seen.name.is_empty() => self.list(seen),
            ("GET", _) => {
                let ranged = range.is_some();
                let Range(from, length) = range.unwrap_or(Range(0, u64::MAX));
                match self.disk.read(&seen.name, from, length) {
                    Some(bytes) => reply::bytes(bytes, ranged),
                    None => refusal(StatusCode::NOT_FOUND, "NoSuchKey"),
                }
            }
            ("PUT", Some(id)) => {
                let part = seen.asks("partNumber").unwrap_or_default();
                if self.disk.add(id, part, body) {
                    reply::tagged(&check::hex(body))
                } else {
                    refusal(StatusCode::NOT_FOUND, "NoSuchUpload")
                }
            }
            ("PUT", None) => {
                self.disk.keep(&seen.name, body);
                reply::tagged(&check::hex(body))
            }
            ("POST", Some(id)) => self.finish(id, body),
            ("POST", None) if seen.asks("uploads").is_some() => {
                let id = self.disk.begin(&seen.name);
                xml(&format!(
                    "<InitiateMultipartUploadResult><UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
                ))
            }
            ("DELETE", Some(id)) if !self.disk.give_up(id) => refusal(StatusCode::NOT_FOUND, "NoSuchUpload"),
            ("DELETE", Some(_)) => reply::empty(),
            ("DELETE", None) => {
                self.disk.remove(&seen.name);
                reply::empty()
            }
            _ => refusal(StatusCode::NOT_IMPLEMENTED, "NotImplemented"),
        }
    }

    fn open(&self, seen: &Seen) -> Response {
        let open: Vec<String> = self
            .disk
            .uploads(seen.asks("prefix").unwrap_or_default())
            .iter()
            .map(|(name, id)| format!("<Upload><Key>{name}</Key><UploadId>{id}</UploadId></Upload>"))
            .collect();
        let open = open.concat();
        xml(&format!(
            "<ListMultipartUploadsResult><IsTruncated>false</IsTruncated>{open}</ListMultipartUploadsResult>"
        ))
    }

    fn list(&self, seen: &Seen) -> Response {
        let after = seen.asks("continuation-token").unwrap_or_default();
        let most = seen.asks("max-keys").and_then(|text| text.parse().ok()).unwrap_or(1000);
        let mut found = self.disk.files(seen.asks("prefix").unwrap_or_default());
        found.retain(|file| file.name.as_str() > after);
        let more = found.len() > most;
        found.truncate(most);
        let next = found.last().filter(|_| more).map_or_else(String::new, |last| {
            format!("<NextContinuationToken>{}</NextContinuationToken>", last.name)
        });
        let entries: Vec<String> = found
            .iter()
            .map(|file| {
                let (name, size) = (&file.name, file.size);
                format!(
                    "<Contents><Key>{name}</Key><LastModified>{}</LastModified><Size>{size}</Size></Contents>",
                    file.changed
                )
            })
            .collect();
        let entries = entries.concat();
        xml(&format!(
            "<ListBucketResult><IsTruncated>{more}</IsTruncated>{next}{entries}</ListBucketResult>"
        ))
    }

    fn finish(&self, id: &str, body: &[u8]) -> Response {
        let list = String::from_utf8_lossy(body);
        let between = |text: &str, name: &str| {
            let rest = text.split_once(&format!("<{name}>"))?.1;
            Some(rest.split_once(&format!("</{name}>"))?.0.to_owned())
        };
        let parts: Option<Vec<(String, String)>> = list
            .split("<Part>")
            .skip(1)
            .map(|part| {
                let tag = between(part, "ETag")?.replace("&quot;", "").replace('"', "");
                Some((between(part, "PartNumber")?, tag))
            })
            .collect();
        match parts.map(|parts| self.disk.finish(id, &parts)) {
            Some(Ok(())) => {
                xml("<CompleteMultipartUploadResult><ETag>&quot;1&quot;</ETag></CompleteMultipartUploadResult>")
            }
            Some(Err(code)) => refusal(StatusCode::BAD_REQUEST, code),
            None => refusal(StatusCode::BAD_REQUEST, "MalformedXML"),
        }
    }
}
