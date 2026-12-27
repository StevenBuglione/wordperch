use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use wordperch_core::java::civil;

use super::library::{Book, Library, TEEN};
use super::reply::{Asked, Reply, answer, json as reply_json, status};

pub const CREATED: &str = "2026-01-01T00:00:00Z";
pub const KEYS: [&str; 2] = ["synthetic-large-one", "synthetic-large-two"];
const DETAIL: &str = "Series/series-detail";
const LONGEST_HOLD: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restriction {
    pub rating: i32,
    pub unknowns: bool,
}

const TEENS: Restriction = Restriction {
    rating: TEEN,
    unknowns: true,
};

#[derive(Debug, Clone, Copy)]
pub struct Reader {
    id: i32,
    pub(super) sections: &'static [i32],
    limit: Option<Restriction>,
}

impl Reader {
    fn of(key: &str, limit: Option<Restriction>) -> Option<Self> {
        match KEYS.iter().position(|known| *known == key)? {
            0 => Some(Self {
                id: 1,
                sections: &[1, 2],
                limit: None,
            }),
            _ => Some(Self {
                id: 2,
                sections: &[1],
                limit,
            }),
        }
    }

    pub(super) fn may_read(self, age: i32) -> bool {
        self.limit
            .is_none_or(|limit| age <= limit.rating && (limit.unknowns || age != 0))
    }

    pub(super) const fn pages_read(self, book: &Book) -> i32 {
        if self.id == 1 { book.read } else { 0 }
    }

    pub(super) fn read_at(book: &Book) -> String {
        let today = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() / 86_400);
        let (year, month, day) = civil(i64::try_from(today).unwrap_or(0) - 1 - i64::from(book.id % 300));
        format!("{year:04}-{month:02}-{day:02}T20:15:00")
    }

    pub(super) fn account(self) -> Value {
        let mut account = json!({"id": self.id, "username": format!("reader{}", self.id), "createdUtc": CREATED,
            "kavitaVersion": crate::library::data::VERSION, "roles": ["Download"]});
        if let (Some(limit), Some(map)) = (self.limit, account.as_object_mut()) {
            map.insert(
                "ageRestriction".into(),
                json!({"ageRating": limit.rating, "includeUnknowns": limit.unknowns}),
            );
        }
        account
    }
}

#[derive(Debug, Default)]
struct Shared {
    limit: Mutex<Option<Restriction>>,
    library: RwLock<Option<Library>>,
    calls: Mutex<BTreeMap<String, usize>>,
    held: Mutex<bool>,
    released: Condvar,
    waiting: Mutex<usize>,
    stopped: AtomicBool,
    away: AtomicBool,
}

#[derive(Debug)]
pub struct LargeKavita {
    address: SocketAddr,
    shared: Arc<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LargeKavita {
    pub fn start(library: Library) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            limit: Mutex::new(Some(TEENS)),
            library: RwLock::new(Some(library)),
            ..Shared::default()
        });
        let serving = Arc::clone(&shared);
        std::thread::spawn(move || accept(&listener, &serving));
        Ok(Self { address, shared })
    }

    #[must_use]
    pub fn base(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut Library) -> T) -> Option<T> {
        self.shared.change(change)
    }

    pub fn restrict(&self, limit: Option<Restriction>) {
        *lock(&self.shared.limit) = limit;
    }

    pub fn go_away(&self, away: bool) {
        self.shared.away.store(away, Ordering::SeqCst);
    }

    pub fn take_calls(&self) -> BTreeMap<String, usize> {
        std::mem::take(&mut lock(&self.shared.calls))
    }

    pub fn hold_details(&self) {
        *lock(&self.shared.held) = true;
    }

    pub fn details_waiting(&self) -> usize {
        *lock(&self.shared.waiting)
    }

    pub fn release_details(&self) {
        *lock(&self.shared.held) = false;
        self.shared.released.notify_all();
    }
}

impl Drop for LargeKavita {
    fn drop(&mut self) {
        self.release_details();
        self.shared.stopped.store(true, Ordering::SeqCst);
        drop(TcpStream::connect(self.address));
    }
}

impl Shared {
    fn change<T>(&self, change: impl FnOnce(&mut Library) -> T) -> Option<T> {
        self.library
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .map(change)
    }

    fn wait_while_held(&self) {
        *lock(&self.waiting) += 1;
        let held = lock(&self.held);
        drop(self.released.wait_timeout_while(held, LONGEST_HOLD, |held| *held));
        *lock(&self.waiting) -= 1;
    }

    fn count(&self, key: Option<&str>, route: &str) {
        let known = route
            .split('/')
            .map(|part| if part.parse::<i32>().is_ok() { "{id}" } else { part })
            .collect::<Vec<_>>()
            .join("/");
        let keyless = key.is_none_or(str::is_empty);
        let known = if keyless {
            format!("{known} without a key")
        } else {
            known
        };
        *lock(&self.calls).entry(known).or_default() += 1;
    }

    fn control(&self, asked: &Asked) -> Reply {
        match asked.route.as_str() {
            "control/calls" => reply_json(&json!(std::mem::take(&mut *lock(&self.calls)))),
            "control/revise" => {
                let count = usize::try_from(asked.number("series").unwrap_or(0)).unwrap_or(0);
                let at = asked.query.get("at").cloned().unwrap_or_default();
                let revised = self.change(|library| library.revise_first(count, &at));
                reply_json(&json!({ "revised": revised }))
            }
            _ => status(404),
        }
    }

    fn reply(&self, key: Option<&str>, asked: &Asked) -> Reply {
        if asked.route.starts_with("control/") {
            return self.control(asked);
        }
        self.count(key, &asked.route);
        if self.away.load(Ordering::SeqCst) {
            return status(503);
        }
        let Some(reader) = key.and_then(|key| Reader::of(key, *lock(&self.limit))) else {
            return status(401);
        };
        if asked.route == DETAIL {
            self.wait_while_held();
        }
        let library = self.library.read().unwrap_or_else(PoisonError::into_inner);
        library
            .as_ref()
            .map_or_else(|| status(503), |library| answer(reader, library, asked))
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.stopped.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let shared = Arc::clone(shared);
        std::thread::spawn(move || drop(converse(stream, &shared)));
    }
}

fn converse(mut stream: TcpStream, shared: &Shared) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    while let Some((key, asked)) = read(&mut reader)? {
        let reply = shared.reply(key.as_deref(), &asked);
        stream.write_all(&written(&reply))?;
    }
    Ok(())
}

fn read(reader: &mut BufReader<TcpStream>) -> std::io::Result<Option<(Option<String>, Asked)>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let target = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
    let (mut key, mut length) = (None, 0_usize);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? <= 2 {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("x-api-key") {
            key = Some(value.trim().to_owned());
        } else if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let query: HashMap<String, String> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (crate::library::decoded(name), crate::library::decoded(value)))
        .collect();
    let asked = Asked {
        route: path.trim_start_matches('/').trim_start_matches("api/").to_owned(),
        query,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    };
    Ok(Some((key, asked)))
}

fn written(reply: &Reply) -> Vec<u8> {
    let mut head = format!(
        "HTTP/1.1 {} Answered\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
        reply.status,
        reply.kind,
        reply.body.len()
    );
    if let Some(pagination) = &reply.pagination {
        let _ = write!(head, "Pagination: {pagination}\r\n");
    }
    head.push_str("\r\n");
    [head.as_bytes(), &reply.body].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(base: &str) -> TcpStream {
        let mut stream = TcpStream::connect(base.trim_start_matches("http://")).unwrap();
        let request = format!(
            "GET /api/Series/series-detail?seriesId=1 HTTP/1.1\r\nx-api-key: {}\r\n\r\n",
            KEYS[0]
        );
        stream.write_all(request.as_bytes()).unwrap();
        stream
    }

    #[test]
    fn held_details_wait_together_until_released() {
        let kavita = LargeKavita::start(Library::generate(50, 7)).unwrap();
        kavita.hold_details();
        let mut streams = [asks(&kavita.base()), asks(&kavita.base()), asks(&kavita.base())];
        let begun = std::time::Instant::now();
        while kavita.details_waiting() < 3 {
            assert!(begun.elapsed() < LONGEST_HOLD, "{} wait", kavita.details_waiting());
            std::thread::yield_now();
        }
        kavita.release_details();
        for stream in &mut streams {
            let mut status = [0; 12];
            stream.read_exact(&mut status).unwrap();
            assert_eq!(status[..9], *b"HTTP/1.1 ");
        }
    }

    #[test]
    fn a_call_without_a_readers_key_is_counted_apart() {
        let shared = Shared::default();
        shared.count(Some("reader-key"), "Account");
        shared.count(Some("reader-key"), "Series/42");
        shared.count(Some(""), "Account");
        shared.count(None, "Account");
        let calls = lock(&shared.calls).clone();
        let expected = [("Account", 1), ("Account without a key", 2), ("Series/{id}", 1)];
        assert_eq!(calls, expected.map(|(route, times)| (route.to_owned(), times)).into());
    }
}
