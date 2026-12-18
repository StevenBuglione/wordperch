//! Kavita 0.9.1.4's REST API over the contract's library, as far as WordPerch uses it (Kotlin `FakeKavita`). Like
//! Kavita, it answers each request only with what the calling key's account may see: its libraries, under its age
//! limit, and downloads only with the Download role. It listens on 127.0.0.1 for as long as it lives.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use super::data::{self, Account, Book, ReadingList, Series};

type Answer = (u16, &'static str, Vec<u8>, Option<String>);

#[derive(Default)]
struct Lists {
    owned: BTreeMap<i32, ReadingList>,
    items: HashMap<(i32, i32), i32>,
    next: i32,
}

impl Lists {
    fn item(&mut self, list: i32, book: i32) -> i32 {
        if let Some(id) = self.items.get(&(list, book)) {
            return *id;
        }
        self.next += 1;
        self.items.insert((list, book), self.next);
        self.next
    }
}

/// The stand-in Kavita. Dropping it stops it.
#[derive(Debug)]
pub struct FakeKavita {
    address: SocketAddr,
    stopped: Arc<AtomicBool>,
}

impl FakeKavita {
    /// Starts one on a free loopback port.
    ///
    /// # Panics
    /// When no loopback port can be bound.
    #[must_use]
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("a loopback port: {e}"));
        let address = listener.local_addr().unwrap_or_else(|e| panic!("its address: {e}"));
        let stopped = Arc::new(AtomicBool::new(false));
        let lists = Arc::new(Mutex::new(Lists {
            owned: data::reading_lists().into_iter().map(|l| (l.id, l)).collect(),
            items: HashMap::new(),
            next: 2000,
        }));
        let flag = stopped.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if flag.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let lists = lists.clone();
                std::thread::spawn(move || serve(stream, &lists));
            }
        });
        Self { address, stopped }
    }

    /// Its base URL, `http://127.0.0.1:<port>/`.
    #[must_use]
    pub fn base(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for FakeKavita {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
    }
}

fn lock(lists: &Mutex<Lists>) -> MutexGuard<'_, Lists> {
    lists.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One request as the routes see it.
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
}

fn serve(stream: TcpStream, lists: &Mutex<Lists>) {
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let Some(request) = read(&mut reader) else { return };
    let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(&request, lists)))
        .unwrap_or_else(|_| (500, "text/plain", b"stand-in failure".to_vec(), None));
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

/// Java's `URLDecoder.decode` in UTF-8: `+` is a space and `%XX` a byte.
fn decode(text: &str) -> String {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                out.push(hex.and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(b'%'));
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn json(value: &Value) -> Answer {
    (200, "application/json", value.to_string().into_bytes(), None)
}

const fn status(code: u16) -> Answer {
    (code, "", Vec::new(), None)
}

fn handle(request: &Request, lists: &Mutex<Lists>) -> Answer {
    if request.route == "Account/login" {
        let wanted = (request.body["username"].as_str(), request.body["password"].as_str());
        return data::ACCOUNTS
            .into_iter()
            .find(|a| a.password.is_some_and(|(u, p)| (Some(u), Some(p)) == wanted))
            .map_or(status(401), |a| json(&json!({ "apiKey": a.secret })));
    }
    let Some(account) = request.key.as_deref().and_then(data::account) else {
        return status(401);
    };
    let visible = data::visible(&account);
    account_routes(request, &account, &visible)
        .or_else(|| series_routes(request, &account, &visible))
        .or_else(|| book_routes(request, &account, &visible))
        .or_else(|| list_routes(request, &account, &visible, lists))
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
                "ageRestriction": {"ageRating": account.age_limit.unwrap_or(0), "includeUnknowns": true},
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
        "Metadata/people-by-role" => {
            let mut people: Vec<data::Person> = Vec::new();
            for s in visible {
                if !people.contains(&s.author) {
                    people.push(s.author);
                }
            }
            json(&Value::from(
                people
                    .iter()
                    .map(|p| json!({"id": p.id, "name": p.name}))
                    .collect::<Vec<_>>(),
            ))
        }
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
                            v["minNumber"] = json!(n);
                        }
                        v
                    })
                    .collect::<Vec<_>>(),
            ))
        }),
        "Series/metadata" => series().map_or(status(404), |s| {
            json(&json!({
                "summary": s.summary, "releaseYear": s.books[0].released[..4].parse::<i32>().unwrap_or(0),
                "genres": s.genres.iter().map(|g| json!({"title": g})).collect::<Vec<_>>(),
                "writers": [{"name": s.author.name}],
            }))
        }),
        "Image/series-cover" => series().map_or(status(404), |s| (200, "image/png", s.cover.clone(), None)),
        _ => return None,
    })
}

/// `Series/v2`: newest first or in ID order, filtered by writer (17) or collection (7), one page, with `Pagination`.
fn page(request: &Request, account: &Account, visible: &[Series]) -> Answer {
    let statements = request.body["statements"].as_array().cloned().unwrap_or_default();
    let newest = request.body["sortOptions"]["sortField"].as_i64() == Some(2);
    let mut rows: Vec<&Series> = visible
        .iter()
        .filter(|s| {
            statements.iter().all(|st| {
                let value = st["value"].as_str().unwrap_or_default();
                match st["field"].as_i64() {
                    Some(17) => s.author.id.to_string() == value,
                    Some(7) => data::COLLECTIONS
                        .iter()
                        .any(|c| c.id.to_string() == value && c.series.contains(&s.id)),
                    _ => panic!("filter field {}", st["field"]),
                }
            })
        })
        .collect();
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
        data::book_of(request.number("chapterId").unwrap_or(-1)).filter(|(s, _)| visible.iter().any(|v| v.id == s.id))
    };
    Some(match request.route.as_str() {
        "Image/chapter-cover" => book().map_or(status(404), |(s, _)| (200, "image/png", s.cover, None)),
        "Download/chapter" => match book() {
            None => status(404),
            Some(_) if !account.can_download => status(403),
            Some((_, b)) => (200, "application/epub+zip", b.content, None),
        },
        "Reader/get-progress" => {
            let id = request.number("chapterId").unwrap_or(-1);
            if book().is_none() {
                return Some(status(404));
            }
            // Kavita answers an unopened book with an empty position rather than a 404.
            let saved = progress(account, id);
            let mut answer = json!({
                "chapterId": if saved.is_some() { id } else { 0 },
                "pageNum": saved.as_ref().map_or(0, |p| p.section),
            });
            if let Some(p) = saved {
                if let Some(anchor) = p.anchor {
                    answer["bookScrollId"] = json!(anchor);
                }
                answer["lastModifiedUtc"] = json!(p.updated);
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
            let title = request.body["title"].as_str().unwrap_or_default().to_owned();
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
            let Some(mut l) = owned(&state, request.body["readingListId"].as_i64()) else {
                return Some(status(404));
            };
            let wanted = &request.body["seriesId"];
            let wanted = wanted.as_str().map_or_else(|| wanted.to_string(), str::to_owned);
            let Some(s) = visible.iter().find(|s| s.id.to_string() == wanted) else {
                return Some(status(404));
            };
            let added: Vec<(i32, i32)> = match request.body["chapterId"].as_i64() {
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
            let Some(mut l) = owned(&state, request.body["readingListId"].as_i64()) else {
                return Some(status(404));
            };
            let item = request.body["readingListItemId"].as_i64();
            let id = l.id;
            l.items.retain(|(_, b)| Some(i64::from(state.item(id, *b))) != item);
            state.owned.insert(l.id, l);
            (200, "text/plain", b"Updated".to_vec(), None)
        }
        _ => return None,
    })
}

/// `Series/{id}`, or 404 for any other route.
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

/// Kavita's name for a numbered volume: "Volume 2".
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
        c["minNumber"] = json!(n);
    }
    if let Some(isbn) = &b.isbn {
        c["isbn"] = json!(isbn);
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
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.read(&mut [0; 1]);
}
