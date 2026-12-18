//! Kotlin's `HelloLibraryProvider`, line for line: it turns the library service's answers into the contract. Core
//! decides who may read what and parses every book; this only answers for the account a link names and moves bytes.
//! The service is behind [`Upstream`], so the same code runs in the component and in the native tests.

use base64::Engine as _;
use serde_json::{Value, json};

use crate::sha256::Sha256;
use crate::wordperch::plugin::library_types::{
    AgeLimit, BookListing, BookRef, CatalogPage, ContentReceipt, CoverImage, LibraryCollection, LibraryInstallation,
    LibrarySection, LinkedAccount, Person, ProgressLocator, SeriesDescription, SeriesFilter, SeriesListing, SeriesPage,
    SeriesRef,
};

/// One of the library contract's failure codes.
pub(crate) type Failure = String;

pub(crate) const UNAVAILABLE: &str = "upstream_unavailable";
pub(crate) const KEY_REJECTED: &str = "upstream_key_rejected";
pub(crate) const NOT_FOUND: &str = "upstream_not_found";
pub(crate) const CONTRACT: &str = "upstream_contract";
pub(crate) const DOWNLOAD_DENIED: &str = "download_denied";
pub(crate) const BOOK_NOT_FOUND: &str = "book_not_found";
pub(crate) const TOO_LARGE: &str = "epub_size_limit";

/// How much of a book is read at a time.
const CHUNK: u32 = 32 * 1024;

/// The library service: the world's `library-upstream` imports.
pub(crate) trait Upstream {
    /// Asks the service `op` with `input`; the answer is JSON. "unavailable" when it can't be reached.
    fn upstream(&self, op: &str, input: &Value) -> Result<String, String>;
    /// The next bytes of a file the service handed over; empty at its end.
    fn read(&self, handle: i32, max: u32) -> Result<Vec<u8>, String>;
    /// Hands bytes to the reader's sink.
    fn sink(&self, bytes: &[u8]) -> Result<(), String>;
}

/// A JSON answer's fields, read as the spike reads them: a missing or mistyped field is empty, zero or false.
trait Fields {
    fn text(&self, key: &str) -> String;
    fn int(&self, key: &str) -> i64;
    fn flag(&self, key: &str) -> bool;
    fn list(&self, key: &str) -> Vec<Value>;
}

impl Fields for Value {
    fn text(&self, key: &str) -> String {
        self[key].as_str().unwrap_or_default().to_owned()
    }

    fn int(&self, key: &str) -> i64 {
        self[key].as_i64().unwrap_or_default()
    }

    fn flag(&self, key: &str) -> bool {
        self[key].as_bool().unwrap_or_default()
    }

    fn list(&self, key: &str) -> Vec<Value> {
        self[key].as_array().cloned().unwrap_or_default()
    }
}

fn int32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

fn optional(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

pub(crate) struct Provider<U> {
    upstream: U,
}

impl<U: Upstream> Provider<U> {
    pub(crate) fn new(upstream: U) -> Self {
        Self { upstream }
    }

    #[cfg(test)]
    pub(crate) fn upstream(&self) -> &U {
        &self.upstream
    }

    /// Runs one service call. Only the contract's own codes leave: a service that can't be reached is
    /// `upstream_unavailable`, anything else it does wrong `upstream_contract`; neither carries the credential.
    fn ask(&self, op: &str, input: Value) -> Result<Value, Failure> {
        match self.upstream.upstream(op, &input) {
            Ok(answer) => serde_json::from_str(&answer).map_err(|_| CONTRACT.into()),
            Err(reason) if reason == "unavailable" => Err(UNAVAILABLE.into()),
            Err(_) => Err(CONTRACT.into()),
        }
    }

    /// The account behind a link. A credential the library doesn't know is `upstream_key_rejected`.
    fn who(&self, link: &str) -> Result<Value, Failure> {
        let account = self.ask("account", json!({ "credential": link }))?;
        if account.is_null() {
            Err(KEY_REJECTED.into())
        } else {
            Ok(account)
        }
    }

    fn visible(&self, account: &Value) -> Result<Vec<Value>, Failure> {
        Ok(self
            .ask("series", json!({ "account": account }))?
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    fn series(&self, account: &Value, id: &str) -> Result<Value, Failure> {
        let found = self.visible(account)?.into_iter().find(|s| s.text("id") == id);
        found.ok_or_else(|| NOT_FOUND.into())
    }

    fn holds(&self, account: &Value, book: &str) -> Result<bool, Failure> {
        let visible = self.visible(account)?;
        Ok(visible
            .iter()
            .any(|s| s.list("books").iter().any(|b| b.text("id") == book)))
    }

    fn read_count(&self, account: &Value, book: &str) -> Result<i32, Failure> {
        let position = self.ask("position", json!({ "account": account, "book": book }))?;
        Ok(i32::from(!position.is_null()))
    }

    pub(crate) fn installation(&self, link: &str) -> Result<LibraryInstallation, Failure> {
        let account = self.who(link)?;
        let installation = self.ask("installation", json!({}))?;
        let administrator = account.flag("administrator");
        // Only an administrator may learn which library this is.
        Ok(LibraryInstallation {
            install_id: administrator.then(|| installation.text("id")),
            version: installation.text("version"),
            administrator,
        })
    }

    pub(crate) fn account(&self, link: &str) -> Result<LinkedAccount, Failure> {
        let account = self.who(link)?;
        Ok(LinkedAccount {
            id: account.text("id"),
            name: account.text("name"),
            created_at: account.text("createdAt"),
            can_download: account.flag("canDownload"),
            age_limit: account["ageLimit"].as_i64().map(|rating| AgeLimit {
                rating: int32(rating),
                include_unrated: true,
            }),
        })
    }

    pub(crate) fn libraries(&self, link: &str) -> Result<Vec<LibrarySection>, Failure> {
        let account = self.who(link)?;
        let sections = self.ask("sections", json!({ "account": account }))?;
        let sections = sections.as_array().cloned().unwrap_or_default();
        Ok(sections
            .iter()
            .map(|s| LibrarySection {
                id: s.text("id"),
                name: s.text("name"),
            })
            .collect())
    }

    pub(crate) fn catalog(&self, link: &str, page: i32, size: i32) -> Result<CatalogPage, Failure> {
        let account = self.who(link)?;
        // A stable order, so core's mirror can page through it.
        let mut all = self.visible(&account)?;
        all.sort_by_key(|s| s.text("id"));
        let (rows, has_more) = page_of(&all, page, size);
        let mut listed = Vec::new();
        for s in rows {
            let books = s.list("books");
            let mut pages_read = 0;
            for book in &books {
                pages_read += self.read_count(&account, &book.text("id"))?;
            }
            listed.push(SeriesListing {
                id: s.text("id"),
                section: s.text("section"),
                name: s.text("name"),
                sort_name: Some(s.text("name")),
                created_at: s.text("createdAt"),
                revision: s.text("revision"),
                word_count: books.iter().map(|b| b.int("words")).sum(),
                pages: int32(books.iter().map(|b| b.int("pages")).sum()),
                pages_read,
                last_read_at: None,
            });
        }
        Ok(CatalogPage { rows: listed, has_more })
    }

    pub(crate) fn books(&self, link: &str, id: &str) -> Result<Vec<BookListing>, Failure> {
        let account = self.who(link)?;
        let s = self.series(&account, id)?;
        let author = &s["author"];
        let mut listed = Vec::new();
        for b in s.list("books") {
            listed.push(BookListing {
                id: b.text("id"),
                number: b["number"].as_f64(),
                volume_name: None,
                title: Some(b.text("title")),
                title_name: Some(b.text("title")),
                range: None,
                special: false,
                pages: int32(b.int("pages")),
                pages_read: self.read_count(&account, &b.text("id"))?,
                last_read_at: None,
                summary: Some(s.text("summary")),
                writers: vec![Person {
                    id: author.text("id"),
                    name: Some(author.text("name")),
                }],
                genres: s
                    .list("genres")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                age_rating: int32(s.int("ageRating")),
                release_date: Some(b.text("released")),
                language: optional(&b["language"]),
                isbn: optional(&b["isbn"]),
                word_count: b.int("words"),
                formats: vec![".epub".into()],
                created_at: Some(s.text("createdAt")),
            });
        }
        Ok(listed)
    }

    pub(crate) fn reading_order(&self, link: &str, id: &str) -> Result<Vec<BookRef>, Failure> {
        let s = self.series(&self.who(link)?, id)?;
        Ok(s.list("books")
            .iter()
            .map(|b| BookRef {
                id: b.text("id"),
                title: Some(b.text("title")),
            })
            .collect())
    }

    pub(crate) fn series_page(
        &self,
        link: &str,
        page: i32,
        size: i32,
        filter: Option<&SeriesFilter>,
    ) -> Result<SeriesPage, Failure> {
        let account = self.who(link)?;
        let collections = match filter {
            Some(SeriesFilter::Collection(_)) => self
                .ask("collections", json!({ "account": account }))?
                .as_array()
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut all = self.visible(&account)?;
        // Newest first; a stable sort keeps the library's own order for ties, as Kotlin's does.
        all.sort_by_key(|s| std::cmp::Reverse(s.text("createdAt")));
        all.retain(|s| match filter {
            None => true,
            Some(SeriesFilter::Author(person)) => s["author"].text("id") == *person,
            Some(SeriesFilter::Collection(wanted)) => collections.iter().any(|c| {
                c.text("id") == *wanted && c.list("series").iter().any(|id| id.as_str() == Some(&s.text("id")))
            }),
        });
        let (rows, has_more) = page_of(&all, page, size);
        Ok(SeriesPage {
            rows: rows.iter().map(series_ref).collect(),
            has_more,
            total: Some(int32(all.len() as i64)),
        })
    }

    pub(crate) fn series_detail(&self, link: &str, id: &str) -> Result<SeriesRef, Failure> {
        Ok(series_ref(&self.series(&self.who(link)?, id)?))
    }

    pub(crate) fn series_metadata(&self, link: &str, id: &str) -> Result<SeriesDescription, Failure> {
        let s = self.series(&self.who(link)?, id)?;
        let year = s
            .list("books")
            .first()
            .and_then(|b| b["released"].as_str().map(|r| r.chars().take(4).collect::<String>()))
            .and_then(|year| year.parse::<i32>().ok());
        Ok(SeriesDescription {
            summary: Some(s.text("summary")),
            genres: s
                .list("genres")
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            release_year: year,
            writers: vec![s["author"].text("name")],
        })
    }

    pub(crate) fn search(&self, link: &str, query: &str) -> Result<Vec<SeriesRef>, Failure> {
        let words = query.trim().to_lowercase();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let found = self.visible(&self.who(link)?)?.into_iter().filter(|s| {
            s.text("name").to_lowercase().contains(&words) || s["author"].text("name").to_lowercase().contains(&words)
        });
        Ok(found.map(|s| series_ref(&s)).collect())
    }

    pub(crate) fn authors(&self, link: &str) -> Result<Vec<Person>, Failure> {
        let mut seen: Vec<Value> = Vec::new();
        for s in self.visible(&self.who(link)?)? {
            if !seen.contains(&s["author"]) {
                seen.push(s["author"].clone());
            }
        }
        Ok(seen
            .iter()
            .map(|a| Person {
                id: a.text("id"),
                name: Some(a.text("name")),
            })
            .collect())
    }

    pub(crate) fn collections(&self, link: &str) -> Result<Vec<LibraryCollection>, Failure> {
        let account = self.who(link)?;
        let visible: Vec<String> = self.visible(&account)?.iter().map(|s| s.text("id")).collect();
        let all = self.ask("collections", json!({ "account": account }))?;
        let all = all.as_array().cloned().unwrap_or_default();
        Ok(all
            .iter()
            .map(|c| {
                let seen = c.list("series");
                let count = seen
                    .iter()
                    .filter(|id| id.as_str().is_some_and(|id| visible.iter().any(|v| v == id)));
                LibraryCollection {
                    id: c.text("id"),
                    title: Some(c.text("title")),
                    item_count: Some(int32(count.count() as i64)),
                }
            })
            .collect())
    }

    pub(crate) fn cover(&self, link: &str, id: &str, book: Option<&str>) -> Result<CoverImage, Failure> {
        let account = self.who(link)?;
        let s = self.series(&account, id)?;
        if let Some(book) = book
            && s.list("books").iter().all(|b| b.text("id") != book)
        {
            return Err(NOT_FOUND.into());
        }
        let image = self.ask("cover", json!({ "account": account, "series": id }))?;
        if image.is_null() {
            return Err(NOT_FOUND.into());
        }
        // The service sends the bytes as base64, since its answers are JSON.
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(image.text("bytes"))
            .map_err(|_| Failure::from(CONTRACT))?;
        Ok(CoverImage {
            type_: image.text("type"),
            bytes,
        })
    }

    /// Streams the book to the sink a chunk at a time, never holding it whole, and stops at `limit`. The receipt's
    /// hash is of exactly what was written; core checks it again.
    pub(crate) fn content(&self, link: &str, book: &str, limit: i64) -> Result<ContentReceipt, Failure> {
        let account = self.who(link)?;
        if !self.holds(&account, book)? {
            return Err(BOOK_NOT_FOUND.into());
        }
        if !account.flag("canDownload") {
            return Err(DOWNLOAD_DENIED.into());
        }
        let file = self.ask("file", json!({ "account": account, "book": book }))?;
        if file.is_null() {
            return Err(BOOK_NOT_FOUND.into());
        }
        let size = file.int("size");
        if size > limit {
            return Err(TOO_LARGE.into());
        }
        let handle = int32(file.int("handle"));
        let mut digest = Sha256::new();
        let mut written: i64 = 0;
        loop {
            let chunk = self
                .upstream
                .read(handle, CHUNK)
                .map_err(|_| Failure::from(UNAVAILABLE))?;
            if chunk.is_empty() {
                break;
            }
            written += chunk.len() as i64;
            if written > limit {
                return Err(TOO_LARGE.into());
            }
            digest.update(&chunk);
            self.upstream.sink(&chunk).map_err(|_| Failure::from(CONTRACT))?;
        }
        Ok(ContentReceipt {
            bytes: written,
            sha256: digest.hex(),
            declared_bytes: Some(size),
        })
    }

    pub(crate) fn progress(&self, link: &str, book: &str) -> Result<Option<ProgressLocator>, Failure> {
        let account = self.who(link)?;
        if !self.holds(&account, book)? {
            return Err(NOT_FOUND.into());
        }
        let position = self.ask("position", json!({ "account": account, "book": book }))?;
        if position.is_null() {
            return Ok(None);
        }
        Ok(Some(ProgressLocator {
            book: book.into(),
            section: position["section"].as_i64().map(int32),
            anchor: optional(&position["anchor"]),
            updated_at: optional(&position["updatedAt"]),
        }))
    }
}

fn series_ref(s: &Value) -> SeriesRef {
    SeriesRef {
        id: s.text("id"),
        section: s.text("section"),
        name: s.text("name"),
    }
}

/// One page of `all`, counting pages from 1, and whether more follow.
fn page_of<T: Clone>(all: &[T], page: i32, size: i32) -> (Vec<T>, bool) {
    let (page, size) = (i64::from(page), i64::from(size));
    let from = usize::try_from(((page - 1) * size).max(0)).unwrap_or(usize::MAX);
    let take = usize::try_from(size.max(0)).unwrap_or(0);
    let rows = all.iter().skip(from).take(take).cloned().collect();
    (rows, page * size < all.len() as i64)
}
