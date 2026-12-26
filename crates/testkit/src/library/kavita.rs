mod lists;
mod people;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::data::{self, Account, Book, ReadingList, Series};
use lists::Lists;

type Answer = (u16, &'static str, Vec<u8>, Option<String>);

#[derive(Debug)]
struct Holdings {
    lists: Mutex<Lists>,
    series: Mutex<Vec<Series>>,
    download_wait: AtomicU64,
    covers_sent: AtomicU64,
    asked: AtomicU64,
}

#[derive(Debug)]
pub struct FakeKavita {
    address: SocketAddr,
    stopped: Arc<AtomicBool>,
    holdings: Arc<Holdings>,
}

impl FakeKavita {
    pub fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let stopped = Arc::new(AtomicBool::new(false));
        let holdings = Arc::new(Holdings {
            lists: Mutex::new(Lists {
                owned: data::reading_lists().into_iter().map(|l| (l.id, l)).collect(),
                items: HashMap::new(),
                next: 2000,
            }),
            series: Mutex::new(data::series()),
            download_wait: AtomicU64::new(0),
            covers_sent: AtomicU64::new(0),
            asked: AtomicU64::new(0),
        });
        let (flag, shared) = (Arc::clone(&stopped), Arc::clone(&holdings));
        std::thread::spawn(move || accept(&listener, &flag, &shared));
        Ok(Self {
            address,
            stopped,
            holdings,
        })
    }

    pub fn rearrange(&self, change: impl FnOnce(&mut Vec<Series>)) {
        change(&mut lock(&self.holdings.series));
    }

    #[must_use]
    pub fn covers_sent(&self) -> u64 {
        self.holdings.covers_sent.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn asked(&self) -> u64 {
        self.holdings.asked.load(Ordering::SeqCst)
    }

    pub fn delay_downloads(&self, wait: Duration) {
        let millis = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        self.holdings.download_wait.store(millis, Ordering::SeqCst);
    }

    #[must_use]
    pub fn base(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for FakeKavita {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        drop(TcpStream::connect(self.address));
    }
}

fn accept(listener: &TcpListener, stopped: &AtomicBool, holdings: &Arc<Holdings>) {
    for stream in listener.incoming() {
        if stopped.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let holdings = Arc::clone(holdings);
        std::thread::spawn(move || serve(stream, &holdings));
    }
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Request {
    route: String,
    query: HashMap<String, String>,
    key: Option<String>,
    body: Value,
}

impl Request {
    fn text(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }

    fn number(&self, name: &str) -> Option<i32> {
        self.text(name)?.parse().ok()
    }

    fn field(&self, name: &str) -> &Value {
        self.body.get(name).unwrap_or(&Value::Null)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "each request has its own thread, and a slow download is what the test asks for"
)]
fn serve(stream: TcpStream, holdings: &Holdings) {
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let Some(request) = read(&mut reader) else { return };
    holdings.asked.fetch_add(1, Ordering::SeqCst);
    if request.route == "Download/chapter" {
        std::thread::sleep(Duration::from_millis(holdings.download_wait.load(Ordering::SeqCst)));
    }
    if matches!(request.route.as_str(), "Image/series-cover" | "Image/chapter-cover") {
        holdings.covers_sent.fetch_add(1, Ordering::SeqCst);
    }
    let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(&request, holdings)))
        .unwrap_or_else(|_| failed());
    respond(stream, answer);
}

fn read(reader: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let target = line.split_whitespace().nth(1)?.to_owned();
    let (mut key, mut length) = (None, 0usize);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? <= 2 {
            break;
        }
        let (name, value) = header.split_once(':')?;
        match name.trim().to_ascii_lowercase().as_str() {
            "x-api-key" => key = Some(value.trim().to_owned()),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    Some(Request {
        route: path.strip_prefix("/api/").unwrap_or(path).to_owned(),
        query: query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                (decode(k), decode(v))
            })
            .collect(),
        key,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    })
}

pub(crate) fn decode(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        match (byte, tail) {
            (b'+', _) => out.push(b' '),
            (b'%', [high, low, after @ ..]) => {
                let hex = std::str::from_utf8(&[*high, *low])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                out.push(hex.unwrap_or(b'%'));
                rest = after;
            }
            (byte, _) => out.push(byte),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn json(value: &Value) -> Answer {
    (200, "application/json", value.to_string().into_bytes(), None)
}

const fn status(code: u16) -> Answer {
    (code, "", Vec::new(), None)
}

fn failed() -> Answer {
    (500, "text/plain", b"stand-in failure".to_vec(), None)
}

fn set(value: &mut Value, key: &str, item: Value) {
    if let Some(map) = value.as_object_mut() {
        map.insert(key.to_owned(), item);
    }
}

fn handle(request: &Request, holdings: &Holdings) -> Answer {
    if request.route == "Account/login" {
        let wanted = (request.field("username").as_str(), request.field("password").as_str());
        return data::ACCOUNTS
            .into_iter()
            .find(|a| a.password.is_some_and(|(u, p)| (Some(u), Some(p)) == wanted))
            .map_or(status(401), |a| json(&json!({ "apiKey": a.secret })));
    }
    let Some(account) = request.key.as_deref().and_then(data::account) else {
        return status(401);
    };
    let visible = data::seen_by(&account, lock(&holdings.series).clone());
    account_routes(request, &account, &visible)
        .or_else(|| series_routes(request, &account, &visible))
        .or_else(|| book_routes(request, &account, &visible))
        .or_else(|| list_routes(request, &account, &visible, &holdings.lists))
        .unwrap_or_else(|| detail(request, &visible))
}

fn account_routes(request: &Request, account: &Account, visible: &[Series]) -> Option<Answer> {
    Some(match request.route.as_str() {
        "Account" => {
            let mut roles = Vec::new();
            if account.administrator {
                roles.push("Admin");
            }
            if account.can_download {
                roles.push("Download");
            }
            json(&json!({
                "id": account.id, "username": account.name, "kavitaVersion": format!("v{}", data::VERSION),
                "createdUtc": account.created, "roles": roles,
                "ageRestriction": {"ageRating": account.age_limit.unwrap_or(-1), "includeUnknowns": true},
            }))
        }
        "Server/server-info-slim" if account.administrator => json(&json!({ "installId": data::INSTALL_ID })),
        "Server/server-info-slim" => status(401),
        "Library/libraries" => json(&Value::from(
            data::SECTIONS
                .iter()
                .filter(|s| account.sections.contains(&s.id))
                .map(|s| json!({"id": s.id, "name": s.name}))
                .collect::<Vec<_>>(),
        )),
        "Metadata/people-by-role" => people::listed(visible),
        "Image/person-cover" => people::picture(request, visible),
        "Collection" => json(&Value::from(
            data::COLLECTIONS
                .iter()
                .map(|c| {
                    let count = c
                        .series
                        .iter()
                        .filter(|id| visible.iter().any(|s| s.id == **id))
                        .count();
                    json!({"id": c.id, "title": c.title, "itemCount": count})
                })
                .collect::<Vec<_>>(),
        )),
        "Search/search" => {
            let words = request.text("queryString").unwrap_or_default().to_lowercase();
            let found: Vec<Value> = visible
                .iter()
                .filter(|s| s.name.to_lowercase().contains(&words) || s.author.name.to_lowercase().contains(&words))
                .map(|s| json!({"seriesId": s.id, "libraryId": s.section, "name": s.name}))
                .collect();
            json(&json!({ "series": found }))
        }
        _ => return None,
    })
}

fn series_routes(request: &Request, account: &Account, visible: &[Series]) -> Option<Answer> {
    let series = || {
        visible
            .iter()
            .find(|s| Some(s.id.to_string().as_str()) == request.text("seriesId"))
    };
    Some(match request.route.as_str() {
        "Series/v2" => page(request, account, visible),
        "Series/series-detail" => series().map_or(status(404), |s| {
            let volumes: Vec<Value> = s
                .books
                .iter()
                .filter_map(|b| {
                    let n = b.number?;
                    Some(json!({"name": volume(n), "minNumber": n, "chapters": [chapter(account, s, b)]}))
                })
                .collect();
            let loose: Vec<Value> = s
                .books
                .iter()
                .filter(|b| b.number.is_none())
                .map(|b| chapter(account, s, b))
                .collect();
            json(&json!({"volumes": volumes, "chapters": loose, "specials": [], "storylineChapters": []}))
        }),
        "Series/volumes" => series().map_or(status(404), |s| {
            json(&Value::from(
                s.books
                    .iter()
                    .map(|b| {
                        let mut v = json!({
                            "name": b.number.map_or(String::new(), volume),
                            "chapters": [{"id": b.id, "titleName": b.title, "title": b.id.to_string()}],
                        });
                        if let Some(n) = b.number {
                            set(&mut v, "minNumber", json!(n));
                        }
                        v
                    })
                    .collect::<Vec<_>>(),
            ))
        }),
        "Series/metadata" => series().map_or(status(404), |s| {
            json(&json!({
                "summary": s.summary, "releaseYear": release_year(s),
                "genres": s.genres.iter().map(|g| json!({"title": g})).collect::<Vec<_>>(),
                "writers": [{"name": s.author.name}],
            }))
        }),
        "Image/series-cover" => series().map_or(status(404), |s| (200, "image/png", s.cover.clone(), None)),
        _ => return None,
    })
}

fn release_year(series: &Series) -> i32 {
    series
        .books
        .first()
        .and_then(|b| b.released.get(..4))
        .and_then(|year| year.parse().ok())
        .unwrap_or(0)
}

fn admits(series: &Series, statements: &[Value]) -> Option<bool> {
    for statement in statements {
        let value = statement["value"].as_str().unwrap_or_default();
        let kept = match statement["field"].as_i64() {
            Some(17) => series.author.id.to_string() == value,
            Some(7) => data::COLLECTIONS
                .iter()
                .any(|c| c.id.to_string() == value && c.series.contains(&series.id)),
            _ => return None,
        };
        if !kept {
            return Some(false);
        }
    }
    Some(true)
}

fn page(request: &Request, account: &Account, visible: &[Series]) -> Answer {
    let statements = request.field("statements").as_array().cloned().unwrap_or_default();
    let newest = request.body.pointer("/sortOptions/sortField").and_then(Value::as_i64) == Some(2);
    let mut rows: Vec<&Series> = Vec::new();
    for series in visible {
        match admits(series, &statements) {
            Some(true) => rows.push(series),
            Some(false) => {}
            None => return failed(),
        }
    }
    if newest {
        rows.sort_by(|a, b| b.created.cmp(a.created));
    } else {
        rows.sort_by_key(|s| s.id);
    }
    let number = request.number("PageNumber").unwrap_or(1);
    let size = request.number("PageSize").unwrap_or(1).max(1);
    let total = i32::try_from(rows.len()).unwrap_or(i32::MAX);
    let pages = (total + size - 1) / size;
    let shown: Vec<Value> = rows
        .iter()
        .skip(usize::try_from((number - 1) * size).unwrap_or(0))
        .take(usize::try_from(size).unwrap_or(0))
        .map(|s| {
            let read = s.books.iter().filter(|b| progress(account, b.id).is_some()).count();
            json!({
                "id": s.id, "libraryId": s.section, "name": s.name, "sortName": s.name, "created": s.created,
                "lastChapterAdded": format!("{}-{}", s.created, s.revision), "lastFolderScanned": s.created,
                "wordCount": s.books.iter().map(|b| b.words).sum::<i64>(),
                "pages": s.books.iter().map(|b| b.pages).sum::<i32>(), "pagesRead": read,
            })
        })
        .collect();
    let pagination =
        format!(r#"{{"currentPage":{number},"itemsPerPage":{size},"totalItems":{total},"totalPages":{pages}}}"#);
    (
        200,
        "application/json",
        Value::from(shown).to_string().into_bytes(),
        Some(pagination),
    )
}

fn book_routes(request: &Request, account: &Account, visible: &[Series]) -> Option<Answer> {
    let book = || {
        let id = request.number("chapterId").unwrap_or(-1);
        visible
            .iter()
            .find_map(|s| Some((s, s.books.iter().find(|b| b.id == id)?)))
    };
    Some(match request.route.as_str() {
        "Image/chapter-cover" => book().map_or(status(404), |(s, _)| (200, "image/png", s.cover.clone(), None)),
        "Download/chapter" => match book() {
            None => status(404),
            Some(_) if !account.can_download => status(403),
            Some((_, b)) => (200, "application/epub+zip", b.content.clone(), None),
        },
        "Reader/get-progress" => {
            let id = request.number("chapterId").unwrap_or(-1);
            if book().is_none() {
                return Some(status(404));
            }
            let saved = progress(account, id);
            let mut answer = json!({
                "chapterId": if saved.is_some() { id } else { 0 },
                "pageNum": saved.as_ref().map_or(0, |p| p.section),
            });
            if let Some(p) = saved {
                if let Some(anchor) = p.anchor {
                    set(&mut answer, "bookScrollId", json!(anchor));
                }
                set(&mut answer, "lastModifiedUtc", json!(p.updated));
            }
            json(&answer)
        }
        _ => return None,
    })
}

fn list_routes(request: &Request, account: &Account, visible: &[Series], lists: &Mutex<Lists>) -> Option<Answer> {
    let mut state = lock(lists);
    let owned = |state: &Lists, id: Option<i64>| {
        let id = i32::try_from(id?).ok()?;
        state.owned.get(&id).filter(|l| l.owner == account.id).cloned()
    };
    Some(match request.route.as_str() {
        "ReadingList/lists" => json(&Value::from(
            state
                .owned
                .values()
                .filter(|l| l.owner == account.id)
                .map(list)
                .collect::<Vec<_>>(),
        )),
        "ReadingList/items" => {
            let Some(l) = owned(&state, request.number("readingListId").map(i64::from)) else {
                return Some(status(404));
            };
            let items: Vec<Value> = l
                .items
                .iter()
                .enumerate()
                .map(|(order, (s, b))| {
                    json!({"id": state.item(l.id, *b), "order": order, "chapterId": b, "seriesId": s})
                })
                .collect();
            json(&Value::from(items))
        }
        "ReadingList/create" => {
            state.next += 1;
            let title = request.field("title").as_str().unwrap_or_default().to_owned();
            let created = ReadingList {
                id: state.next,
                owner: account.id,
                title,
                items: Vec::new(),
            };
            state.owned.insert(created.id, created.clone());
            json(&list(&created))
        }
        "ReadingList/update-by-chapter" | "ReadingList/update-by-series" => {
            let Some(mut l) = owned(&state, request.field("readingListId").as_i64()) else {
                return Some(status(404));
            };
            let wanted = request.field("seriesId");
            let wanted = wanted.as_str().map_or_else(|| wanted.to_string(), str::to_owned);
            let Some(s) = visible.iter().find(|s| s.id.to_string() == wanted) else {
                return Some(status(404));
            };
            let added: Vec<(i32, i32)> = match request.field("chapterId").as_i64() {
                Some(chapter) => vec![(s.id, i32::try_from(chapter).unwrap_or(-1))],
                None => s.books.iter().map(|b| (s.id, b.id)).collect(),
            };
            for item in added {
                if !l.items.contains(&item) {
                    l.items.push(item);
                }
            }
            state.owned.insert(l.id, l);
            (200, "text/plain", b"Updated".to_vec(), None)
        }
        "ReadingList/delete-item" => {
            let Some(mut l) = owned(&state, request.field("readingListId").as_i64()) else {
                return Some(status(404));
            };
            let item = request.field("readingListItemId").as_i64();
            let id = l.id;
            l.items.retain(|(_, b)| Some(i64::from(state.item(id, *b))) != item);
            state.owned.insert(l.id, l);
            (200, "text/plain", b"Updated".to_vec(), None)
        }
        _ => return None,
    })
}

fn detail(request: &Request, visible: &[Series]) -> Answer {
    let Some(id) = request
        .route
        .strip_prefix("Series/")
        .filter(|id| id.parse::<i32>().is_ok())
    else {
        return status(404);
    };
    visible
        .iter()
        .find(|s| s.id.to_string() == id)
        .map_or(status(404), |s| {
            json(&json!({"id": s.id, "libraryId": s.section, "name": s.name}))
        })
}

fn volume(number: f64) -> String {
    format!("Volume {number}")
}

fn progress(account: &Account, book: i32) -> Option<data::Progress> {
    data::PROGRESS
        .into_iter()
        .find(|p| p.account == account.id && p.book == book)
}

fn list(l: &ReadingList) -> Value {
    let owner = data::ACCOUNTS.iter().find(|a| a.id == l.owner).map_or("", |a| a.name);
    json!({"id": l.id, "title": l.title, "itemCount": l.items.len(), "promoted": false, "ownerUserName": owner})
}

fn chapter(account: &Account, s: &Series, b: &Book) -> Value {
    let mut c = json!({
        "id": b.id, "title": b.id.to_string(), "titleName": b.title, "pages": b.pages,
        "pagesRead": i32::from(progress(account, b.id).is_some()), "summary": s.summary,
        "writers": [{"id": s.author.id, "name": s.author.name}],
        "genres": s.genres.iter().map(|g| json!({"title": g})).collect::<Vec<_>>(), "ageRating": s.age_rating,
        "releaseDate": format!("{}T00:00:00", b.released), "language": "en", "wordCount": b.words,
        "files": [{"extension": ".epub"}], "createdUtc": s.created,
    });
    if let Some(n) = b.number {
        set(&mut c, "minNumber", json!(n));
    }
    if let Some(isbn) = &b.isbn {
        set(&mut c, "isbn", json!(isbn));
    }
    c
}

fn respond(mut stream: TcpStream, (status, kind, body, pagination): Answer) {
    let reason = match status {
        200 => "OK",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if !kind.is_empty() {
        let _ = write!(head, "Content-Type: {kind}\r\n");
    }
    if let Some(pagination) = pagination {
        let _ = write!(head, "Pagination: {pagination}\r\n");
    }
    head.push_str("\r\n");
    drop(stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body)));
    drop(stream.flush());
    drop(stream.shutdown(std::net::Shutdown::Write));
    drop(stream.read(&mut [0; 1]));
}
