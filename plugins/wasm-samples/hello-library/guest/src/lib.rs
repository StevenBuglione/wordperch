//! Hello Library as a WebAssembly guest (#94): the same provider logic as the Kotlin sample's `HelloLibraryProvider`,
//! compiled to a core Wasm module. It can reach nothing but the four functions the host grants it in the `wordperch`
//! import module: the library service ("upstream"), reading a book file it was handed, and writing to the reader's sink.
//!
//! The ABI is JSON over linear memory, described by `wit/library.wit`: the host calls `wp-call` with an operation's name
//! and its arguments as JSON, and gets back `{"ok": value}` or `{"error": code}`, where `code` is one of the library
//! contract's failure codes.

mod json;
mod sha256;

use json::{n, obj, opt_s, parse, s, Json};


// ---- Failure codes: the library contract's, exactly ------------------------------------------------------------------

const UNAVAILABLE: &str = "upstream_unavailable";
const KEY_REJECTED: &str = "upstream_key_rejected";
const NOT_FOUND: &str = "upstream_not_found";
const CONTRACT: &str = "upstream_contract";
const UNSUPPORTED: &str = "upstream_unsupported";
const DOWNLOAD_DENIED: &str = "download_denied";
const BOOK_NOT_FOUND: &str = "book_not_found";
const TOO_LARGE: &str = "epub_size_limit";

type Out = Result<Json, &'static str>;

// ---- What the host grants ------------------------------------------------------------------------------------------

#[link(wasm_import_module = "wordperch")]
extern "C" {
    /// Asks the library service; returns the length of its JSON answer, which `upstream_take` then copies in.
    fn upstream(op: *const u8, op_len: usize, input: *const u8, input_len: usize) -> i32;
    fn upstream_take(into: *mut u8);
    /// Reads up to `cap` bytes of an opened book file: the count, 0 at its end, or -1 when the service failed.
    fn read(handle: i32, into: *mut u8, cap: usize) -> i32;
    /// Hands bytes to the reader's sink: 0, or -1 when the host stopped taking them.
    fn sink(from: *const u8, len: usize) -> i32;
}

fn ask(op: &str, input: Json) -> Out {
    let text = input.to_string();
    let len = unsafe { upstream(op.as_ptr(), op.len(), text.as_ptr(), text.len()) };
    if len < 0 { return Err(CONTRACT) }
    let mut buf = vec![0u8; len as usize];
    unsafe { upstream_take(buf.as_mut_ptr()) };
    let answer = core::str::from_utf8(&buf).ok().and_then(|t| parse(t).ok()).ok_or(CONTRACT)?;
    match answer.get("error").str() {
        Some("unavailable") => Err(UNAVAILABLE),
        Some(_) => Err(CONTRACT),
        None => Ok(answer.get("ok").clone()),
    }
}

// ---- The exports -----------------------------------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn wp_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buf.as_mut_ptr();
    core::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn wp_free(ptr: *mut u8, len: usize) { drop(Vec::from_raw_parts(ptr, 0, len.max(1))) }

/// Runs one operation. The answer is written to fresh memory the host frees: its address in the high 32 bits, its
/// length in the low.
#[no_mangle]
pub unsafe extern "C" fn wp_call(op: *const u8, op_len: usize, input: *const u8, input_len: usize) -> u64 {
    let op = core::str::from_utf8(core::slice::from_raw_parts(op, op_len)).unwrap_or("");
    let input = core::str::from_utf8(core::slice::from_raw_parts(input, input_len)).ok().and_then(|t| parse(t).ok());
    let result = match input { Some(input) => dispatch(op, &input), None => Err(CONTRACT) };
    let answer = match result { Ok(v) => obj(vec![("ok", v)]), Err(code) => obj(vec![("error", s(code))]) }.to_string();
    let bytes = answer.into_bytes();
    let (ptr, len) = (wp_alloc(bytes.len()), bytes.len());
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, len);
    ((ptr as u64) << 32) | len as u64
}

fn dispatch(op: &str, input: &Json) -> Out {
    let link = input.text("link");
    match op {
        "installation" => installation(&link),
        "account" => account(&link),
        "libraries" => libraries(&link),
        "catalog" => catalog(&link, input.int("page"), input.int("size")),
        "books" => books(&link, &input.text("series")),
        "reading-order" => reading_order(&link, &input.text("series")),
        "series" => series_page(&link, input.int("page"), input.int("size"), input.get("filter")),
        "series-detail" => Ok(series_ref(&series(&who(&link)?, &input.text("series"))?)),
        "series-metadata" => series_metadata(&link, &input.text("series")),
        "search" => search(&link, &input.text("query")),
        "authors" => authors(&link),
        "collections" => collections(&link),
        "cover" => cover(&link, &input.text("series"), input.get("book").str()),
        "content" => content(&link, &input.text("book"), input.int("limit")),
        "progress" => progress(&link, &input.text("book")),
        _ => Err(UNSUPPORTED),
    }
}

// ---- The provider: HelloLibraryProvider, line for line ---------------------------------------------------------------

/// The account behind a credential. One the library doesn't know is `upstream_key_rejected`.
fn who(link: &str) -> Out {
    let account = ask("account", obj(vec![("credential", s(link))]))?;
    if account.is_null() { Err(KEY_REJECTED) } else { Ok(account) }
}

fn visible(account: &Json) -> Result<Vec<Json>, &'static str> {
    Ok(ask("series", obj(vec![("account", account.clone())]))?.arr().to_vec())
}

fn series(account: &Json, id: &str) -> Out {
    visible(account)?.into_iter().find(|s| s.text("id") == id).ok_or(NOT_FOUND)
}

fn holds(account: &Json, book: &str) -> Result<bool, &'static str> {
    Ok(visible(account)?.iter().any(|s| s.get("books").arr().iter().any(|b| b.text("id") == book)))
}

fn read_count(account: &Json, book: &str) -> Result<f64, &'static str> {
    Ok(if ask("position", obj(vec![("account", account.clone()), ("book", s(book))]))?.is_null() { 0.0 } else { 1.0 })
}

fn series_ref(s_: &Json) -> Json { obj(vec![("id", s(&s_.text("id"))), ("section", s(&s_.text("section"))), ("name", s(&s_.text("name")))]) }

fn installation(link: &str) -> Out {
    let account = who(link)?;
    let install = ask("installation", Json::Obj(vec![]))?;
    let admin = account.get("administrator").boolean();
    // Only an administrator may learn which library this is.
    Ok(obj(vec![
        ("installId", if admin { s(&install.text("id")) } else { Json::Null }),
        ("version", s(&install.text("version"))),
        ("administrator", Json::Bool(admin)),
    ]))
}

fn account(link: &str) -> Out {
    let a = who(link)?;
    let limit = a.get("ageLimit");
    Ok(obj(vec![
        ("id", s(&a.text("id"))), ("name", s(&a.text("name"))), ("createdAt", s(&a.text("createdAt"))),
        ("canDownload", Json::Bool(a.get("canDownload").boolean())),
        ("ageLimit", if limit.is_null() { Json::Null } else { obj(vec![("rating", limit.clone()), ("includeUnrated", Json::Bool(true))]) }),
    ]))
}

fn libraries(link: &str) -> Out {
    let account = who(link)?;
    let sections = ask("sections", obj(vec![("account", account)]))?;
    Ok(Json::Arr(sections.arr().iter().map(|x| obj(vec![("id", s(&x.text("id"))), ("name", s(&x.text("name")))])).collect()))
}

fn page_of<T: Clone>(all: &[T], page: i64, size: i64) -> (Vec<T>, bool) {
    let from = ((page - 1) * size).max(0) as usize;
    let rows = all.iter().skip(from).take(size.max(0) as usize).cloned().collect();
    (rows, ((page * size) as usize) < all.len())
}

fn catalog(link: &str, page: i64, size: i64) -> Out {
    let account = who(link)?;
    // A stable order, so core's mirror can page through it.
    let mut all = visible(&account)?;
    all.sort_by(|a, b| a.text("id").cmp(&b.text("id")));
    let (rows, more) = page_of(&all, page, size);
    let mut listed = Vec::new();
    for x in rows {
        let books = x.get("books").arr();
        let mut read = 0.0;
        for b in books { read += read_count(&account, &b.text("id"))? }
        listed.push(obj(vec![
            ("id", s(&x.text("id"))), ("section", s(&x.text("section"))), ("name", s(&x.text("name"))), ("sortName", s(&x.text("name"))),
            ("createdAt", s(&x.text("createdAt"))), ("revision", s(&x.text("revision"))),
            ("wordCount", n(books.iter().map(|b| b.int("words")).sum::<i64>() as f64)),
            ("pages", n(books.iter().map(|b| b.int("pages")).sum::<i64>() as f64)),
            ("pagesRead", n(read)), ("lastReadAt", Json::Null),
        ]));
    }
    Ok(obj(vec![("rows", Json::Arr(listed)), ("hasMore", Json::Bool(more))]))
}

fn books(link: &str, id: &str) -> Out {
    let account = who(link)?;
    let x = series(&account, id)?;
    let author = x.get("author");
    let mut out = Vec::new();
    for b in x.get("books").arr() {
        out.push(obj(vec![
            ("id", s(&b.text("id"))), ("number", b.get("number").clone()), ("volumeName", Json::Null), ("title", s(&b.text("title"))),
            ("titleName", s(&b.text("title"))), ("range", Json::Null), ("special", Json::Bool(false)), ("pages", b.get("pages").clone()),
            ("pagesRead", n(read_count(&account, &b.text("id"))?)), ("lastReadAt", Json::Null), ("summary", s(&x.text("summary"))),
            ("writers", Json::Arr(vec![obj(vec![("id", s(&author.text("id"))), ("name", s(&author.text("name")))])])),
            ("genres", x.get("genres").clone()), ("ageRating", x.get("ageRating").clone()), ("releaseDate", s(&b.text("released"))),
            ("language", opt_s(b.get("language").str())), ("isbn", opt_s(b.get("isbn").str())), ("wordCount", b.get("words").clone()),
            ("formats", Json::Arr(vec![s(".epub")])), ("createdAt", s(&x.text("createdAt"))),
        ]));
    }
    Ok(Json::Arr(out))
}

fn reading_order(link: &str, id: &str) -> Out {
    let x = series(&who(link)?, id)?;
    Ok(Json::Arr(x.get("books").arr().iter().map(|b| obj(vec![("id", s(&b.text("id"))), ("title", s(&b.text("title")))])).collect()))
}

fn series_page(link: &str, page: i64, size: i64, filter: &Json) -> Out {
    let account = who(link)?;
    let kind = filter.text("kind");
    let collections = if kind == "collection" { ask("collections", obj(vec![("account", account.clone())]))?.arr().to_vec() } else { vec![] };
    let mut all = visible(&account)?;
    // Newest first; a stable sort keeps the library's own order for ties, as Kotlin's does.
    all.sort_by(|a, b| b.text("createdAt").cmp(&a.text("createdAt")));
    let wanted = filter.text("id");
    all.retain(|x| match kind.as_str() {
        "author" => x.get("author").text("id") == wanted,
        "collection" => collections.iter().any(|c| c.text("id") == wanted && c.get("series").arr().iter().any(|id| id.str() == Some(&x.text("id")))),
        _ => true,
    });
    let (rows, more) = page_of(&all, page, size);
    Ok(obj(vec![("rows", Json::Arr(rows.iter().map(series_ref).collect())), ("hasMore", Json::Bool(more)), ("total", n(all.len() as f64))]))
}

fn series_metadata(link: &str, id: &str) -> Out {
    let x = series(&who(link)?, id)?;
    let year = x.get("books").arr().first().and_then(|b| b.get("released").str()).and_then(|r| r.chars().take(4).collect::<String>().parse::<i64>().ok());
    Ok(obj(vec![
        ("summary", s(&x.text("summary"))), ("genres", x.get("genres").clone()),
        ("releaseYear", year.map(|y| n(y as f64)).unwrap_or(Json::Null)), ("writers", Json::Arr(vec![s(&x.get("author").text("name"))])),
    ]))
}

fn search(link: &str, query: &str) -> Out {
    let words = query.trim().to_lowercase();
    if words.is_empty() { return Ok(Json::Arr(vec![])) }
    let all = visible(&who(link)?)?;
    Ok(Json::Arr(all.iter().filter(|x| x.text("name").to_lowercase().contains(&words) || x.get("author").text("name").to_lowercase().contains(&words)).map(series_ref).collect()))
}

fn authors(link: &str) -> Out {
    let mut seen: Vec<Json> = Vec::new();
    for x in visible(&who(link)?)? {
        let a = x.get("author").clone();
        if !seen.contains(&a) { seen.push(a) }
    }
    Ok(Json::Arr(seen.iter().map(|a| obj(vec![("id", s(&a.text("id"))), ("name", s(&a.text("name")))])).collect()))
}

fn collections(link: &str) -> Out {
    let account = who(link)?;
    let ids: Vec<String> = visible(&account)?.iter().map(|x| x.text("id")).collect();
    let all = ask("collections", obj(vec![("account", account)]))?;
    Ok(Json::Arr(all.arr().iter().map(|c| obj(vec![
        ("id", s(&c.text("id"))), ("title", s(&c.text("title"))),
        ("itemCount", n(c.get("series").arr().iter().filter(|id| id.str().map_or(false, |i| ids.iter().any(|v| v == i))).count() as f64)),
    ])).collect()))
}

fn cover(link: &str, id: &str, book: Option<&str>) -> Out {
    let account = who(link)?;
    let x = series(&account, id)?;
    if let Some(book) = book { if x.get("books").arr().iter().all(|b| b.text("id") != book) { return Err(NOT_FOUND) } }
    let image = ask("cover", obj(vec![("account", account), ("series", s(id))]))?;
    if image.is_null() { return Err(NOT_FOUND) }
    // The bytes stay base64 end to end: the guest never needs to look at them.
    Ok(obj(vec![("type", s(&image.text("type"))), ("bytes", s(&image.text("bytes")))]))
}

/// Streams the book to the sink a chunk at a time, never holding it whole, and stops at `limit`. The receipt's hash is
/// of exactly what was written.
fn content(link: &str, book: &str, limit: i64) -> Out {
    let account = who(link)?;
    if !holds(&account, book)? { return Err(BOOK_NOT_FOUND) }
    if !account.get("canDownload").boolean() { return Err(DOWNLOAD_DENIED) }
    let file = ask("file", obj(vec![("account", account), ("book", s(book))]))?;
    if file.is_null() { return Err(BOOK_NOT_FOUND) }
    let size = file.int("size");
    if size > limit { return Err(TOO_LARGE) }
    let handle = file.int("handle") as i32;
    let mut digest = sha256::Sha256::new();
    let mut written: i64 = 0;
    let mut buf = vec![0u8; 32 * 1024];
    loop {
        let got = unsafe { read(handle, buf.as_mut_ptr(), buf.len()) };
        if got < 0 { return Err(UNAVAILABLE) }
        if got == 0 { break }
        written += got as i64;
        if written > limit { return Err(TOO_LARGE) }
        let chunk = &buf[..got as usize];
        digest.update(chunk);
        if unsafe { sink(chunk.as_ptr(), chunk.len()) } < 0 { return Err(CONTRACT) }
    }
    Ok(obj(vec![("bytes", n(written as f64)), ("sha256", s(&digest.hex())), ("declaredBytes", n(size as f64))]))
}

fn progress(link: &str, book: &str) -> Out {
    let account = who(link)?;
    if !holds(&account, book)? { return Err(NOT_FOUND) }
    let p = ask("position", obj(vec![("account", account), ("book", s(book))]))?;
    if p.is_null() { return Ok(Json::Null) }
    Ok(obj(vec![("book", s(book)), ("section", p.get("section").clone()), ("anchor", p.get("anchor").clone()), ("updatedAt", p.get("updatedAt").clone())]))
}
