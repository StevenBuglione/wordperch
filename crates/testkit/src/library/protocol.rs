use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse as _, Response};
use serde_json::{Value, json};
use wordperch_library_provider_api::{
    BookListing, BookRef, CatalogPage, LibraryCollection, LibraryFailure, LibraryInstallation, LibraryProvider as _,
    LibrarySection, LinkedAccount, PageRequest, Person, ProgressLocator, SeriesFilter, SeriesListing, SeriesMetadata,
    SeriesPage, SeriesRef,
};

use super::kavita::decode;
use super::{ContractIds, InMemoryLibraryProvider};

type Asked = HashMap<String, String>;
type Shelves = Arc<InMemoryLibraryProvider>;

#[derive(Debug)]
pub struct ProtocolServer {
    address: SocketAddr,
    serving: tokio::task::JoinHandle<()>,
}

impl ProtocolServer {
    pub async fn start(ids: ContractIds) -> std::io::Result<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let shelves = Arc::new(InMemoryLibraryProvider::new(&[], ids));
        let router = Router::new().fallback(answer).with_state(shelves);
        let serving = tokio::spawn(async move { drop(axum::serve(listener, router).await) });
        Ok(Self { address, serving })
    }

    #[must_use]
    pub fn base(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for ProtocolServer {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

fn asks(uri: &Uri) -> Asked {
    let pairs = uri.query().unwrap_or_default().split('&');
    pairs
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (decode(name), decode(&value.replace('+', " "))))
        .collect()
}

async fn answer(State(shelves): State<Shelves>, uri: Uri, headers: HeaderMap) -> Response {
    let asked = asks(&uri);
    let link = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "))
        .unwrap_or_default();
    let parts: Vec<String> = uri.path().split('/').skip(1).map(decode).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let answered = match parts.as_slice() {
        ["v1", "series", series, "cover"] => cover(&shelves, link, series, &asked).await,
        ["v1", "books", book, "content"] => content(&shelves, link, book).await,
        ["v1", rest @ ..] => told(&shelves, link, rest, &asked)
            .await
            .map(|value| ([("content-type", "application/json")], value.to_string()).into_response()),
        _ => Err(LibraryFailure::NOT_FOUND),
    };
    answered.unwrap_or_else(|failure| status(failure).into_response())
}

fn status(failure: LibraryFailure) -> StatusCode {
    match failure {
        LibraryFailure::KEY_REJECTED => StatusCode::UNAUTHORIZED,
        LibraryFailure::ACCESS_DENIED | LibraryFailure::DOWNLOAD_DENIED => StatusCode::FORBIDDEN,
        LibraryFailure::NOT_FOUND | LibraryFailure::BOOK_NOT_FOUND => StatusCode::NOT_FOUND,
        _ => StatusCode::BAD_GATEWAY,
    }
}

async fn cover(shelves: &Shelves, link: &str, series: &str, asked: &Asked) -> Result<Response, LibraryFailure> {
    let book = asked.get("book").map(String::as_str);
    let cover = shelves.cover(link, series, book).await?;
    Ok(([("content-type", cover.content_type)], cover.bytes).into_response())
}

async fn content(shelves: &Shelves, link: &str, book: &str) -> Result<Response, LibraryFailure> {
    let mut bytes = Vec::new();
    shelves.content(link, book, u64::MAX, &mut bytes).await?;
    Ok(([("content-type", "application/epub+zip")], Body::from(bytes)).into_response())
}

fn page(asked: &Asked) -> Result<PageRequest, LibraryFailure> {
    let number = |name: &str| asked.get(name)?.parse().ok();
    number("page")
        .zip(number("size"))
        .and_then(|(page, size)| PageRequest::new(page, size))
        .ok_or(LibraryFailure::CONTRACT)
}

fn all<T>(rows: &[T], one: impl Fn(&T) -> Value) -> Value {
    rows.iter().map(one).collect()
}

async fn told(shelves: &Shelves, link: &str, parts: &[&str], asked: &Asked) -> Result<Value, LibraryFailure> {
    Ok(match parts {
        ["installation"] => installation(&shelves.installation(link).await?),
        ["account"] => account(&shelves.account(link).await?),
        ["sections"] => all(&shelves.libraries(link).await?, section),
        ["catalog"] => catalog(&shelves.catalog(link, page(asked)?).await?),
        ["series"] => {
            let author = asked.get("author").cloned().map(SeriesFilter::Author);
            let filter = author.or_else(|| asked.get("collection").cloned().map(SeriesFilter::Collection));
            series(&shelves.series(link, page(asked)?, filter.as_ref()).await?)
        }
        ["series", id] => reference(&shelves.series_detail(link, id).await?),
        ["series", id, "metadata"] => metadata(&shelves.series_metadata(link, id).await?),
        ["series", id, "books"] => all(&shelves.books(link, id).await?, book),
        ["series", id, "reading-order"] => all(&shelves.reading_order(link, id).await?, titled),
        ["search"] => {
            let words = asked.get("q").map_or("", String::as_str);
            all(&shelves.search(link, words).await?, reference)
        }
        ["authors"] => all(&shelves.authors(link).await?, person),
        ["collections"] => all(&shelves.collections(link).await?, collection),
        ["books", id, "progress"] => shelves.progress(link, id).await?.as_ref().map_or(Value::Null, place),
        _ => return Err(LibraryFailure::NOT_FOUND),
    })
}

fn installation(it: &LibraryInstallation) -> Value {
    json!({"installId": it.install_id, "version": it.version, "administrator": it.administrator})
}

fn account(it: &LinkedAccount) -> Value {
    let limit = it
        .age_limit
        .map(|limit| json!({"rating": limit.rating, "includeUnrated": limit.include_unrated}));
    json!({
        "id": it.id, "name": it.name, "createdAt": it.created_at, "canDownload": it.can_download, "ageLimit": limit,
    })
}

fn section(it: &LibrarySection) -> Value {
    json!({"id": it.id, "name": it.name})
}

fn reference(it: &SeriesRef) -> Value {
    json!({"id": it.id, "section": it.section, "name": it.name})
}

fn titled(it: &BookRef) -> Value {
    json!({"id": it.id, "title": it.title})
}

fn person(it: &Person) -> Value {
    json!({"id": it.id, "name": it.name})
}

fn collection(it: &LibraryCollection) -> Value {
    json!({"id": it.id, "title": it.title, "itemCount": it.item_count})
}

fn series(it: &SeriesPage) -> Value {
    json!({"rows": all(&it.rows, reference), "hasMore": it.has_more, "total": it.total})
}

fn catalog(it: &CatalogPage) -> Value {
    json!({"rows": all(&it.rows, listing), "hasMore": it.has_more})
}

fn listing(it: &SeriesListing) -> Value {
    json!({
        "id": it.id, "section": it.section, "name": it.name, "sortName": it.sort_name, "createdAt": it.created_at,
        "revision": it.revision, "wordCount": it.word_count, "pages": it.pages, "pagesRead": it.pages_read,
        "lastReadAt": it.last_read_at,
    })
}

fn metadata(it: &SeriesMetadata) -> Value {
    json!({
        "summary": it.summary, "genres": it.genres, "releaseYear": it.release_year, "writers": it.writers,
        "totalCount": it.total_count,
    })
}

fn place(it: &ProgressLocator) -> Value {
    json!({
        "book": it.book, "section": it.section, "anchor": it.anchor, "fraction": it.fraction, "locator": it.locator,
        "updatedAt": it.updated_at,
    })
}

fn book(it: &BookListing) -> Value {
    json!({
        "id": it.id, "number": it.number, "volumeName": it.volume_name, "title": it.title, "titleName": it.title_name,
        "range": it.range, "special": it.special, "pages": it.pages, "pagesRead": it.pages_read,
        "lastReadAt": it.last_read_at, "summary": it.summary, "writers": all(&it.writers, person),
        "genres": it.genres, "ageRating": it.age_rating, "releaseDate": it.release_date, "language": it.language,
        "isbn": it.isbn, "wordCount": it.word_count, "formats": it.formats, "createdAt": it.created_at,
        "tags": it.tags,
    })
}
