//! The browsing calls the library contract makes besides the catalogue (Kotlin `Kavita.series`, `writers`,
//! `collections`, `search`, `metadata` and `readerProgress`): newest series with a filter, writers, collections,
//! search, a series' metadata and the reader's place in one book, each with Kotlin's failure mapping.

use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use wordperch_library_protocol::{LibraryCollection, Person, ProgressLocator, SeriesMetadata, SeriesRef};

use crate::catalog::{Metadata, Obj, Pagination, ReaderProgress, id};
use crate::setup::book_title;
use crate::{Failure, Kavita, reply, reply_with_header};

/// One of Kavita's series filters (`KavitaFilter`): field 17 is Writers and field 7 is collection tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Writer(i32),
    Collection(i32),
}

impl Filter {
    const fn statement(self) -> (i32, i32) {
        match self {
            Self::Writer(id) => (17, id),
            Self::Collection(id) => (7, id),
        }
    }
}

/// A page of series, newest first (`KavitaPage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesPage {
    pub rows: Vec<SeriesRef>,
    pub more: bool,
    /// Kavita's count of every series the filter matches, when its `Pagination` header gives one.
    pub total: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: i32,
    library_id: i32,
    name: String,
}

#[derive(Deserialize)]
struct People {
    id: i32,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Collection {
    id: i32,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    item_count: Option<i32>,
}

#[derive(Deserialize)]
struct Search {
    series: Vec<Obj<SearchItem>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchItem {
    series_id: i32,
    library_id: i32,
    name: String,
}

fn reference(id: i32, library: i32, name: &str) -> SeriesRef {
    SeriesRef {
        id: id.to_string(),
        section: library.to_string(),
        name: book_title(name),
    }
}

impl Kavita {
    /// One page of series, newest first, as the library's "Recently added", narrowed by `filter` (`Kavita.series`).
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn newest_series(
        &self,
        key: &str,
        page: u32,
        size: u32,
        filter: Option<Filter>,
    ) -> Result<SeriesPage, Failure> {
        let statements = filter.map_or_else(
            || "[]".to_owned(),
            |f| {
                let (field, id) = f.statement();
                format!(r#"[{{"comparison":0,"field":{field},"value":"{id}"}}]"#)
            },
        );
        let body = format!(
            r#"{{"statements":{statements},"combination":1,"entityType":0,"sortOptions":{{"sortField":2,"isAscending":false}}}}"#
        );
        let sent = self
            .http
            .post(format!(
                "{}?PageNumber={page}&PageSize={size}",
                self.endpoint("Series/v2")
            ))
            .header("x-api-key", key)
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await;
        let (rows, pagination): (Vec<Obj<Row>>, _) = reply_with_header(sent, "Pagination").await?;
        let info = match pagination {
            Some(text) => Some(
                serde_json::from_str::<Obj<Pagination>>(&text)
                    .map_err(|_| Failure("upstream_contract"))?
                    .0,
            ),
            None => None,
        };
        Ok(SeriesPage {
            more: info.as_ref().map_or(rows.len() == size as usize, |i| {
                i64::from(page) < i64::from(i.total_pages)
            }),
            total: info.and_then(|i| i.total_items).filter(|n| *n >= 0),
            rows: rows
                .into_iter()
                .map(|Obj(r)| reference(r.id, r.library_id, &r.name))
                .collect(),
        })
    }

    /// The writers in the libraries the account may read (`Metadata/people-by-role`, role 3).
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn writers(&self, key: &str) -> Result<Vec<Person>, Failure> {
        let people: Vec<Obj<People>> = reply(
            self.http
                .get(format!("{}?role=3", self.endpoint("Metadata/people-by-role")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(people
            .into_iter()
            .map(|Obj(p)| Person {
                id: p.id.to_string(),
                name: p.name,
            })
            .collect())
    }

    /// The collections the account can see: its own and those its server promotes (`Collection`).
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn collections(&self, key: &str) -> Result<Vec<LibraryCollection>, Failure> {
        let listed: Vec<Obj<Collection>> = reply(
            self.http
                .get(self.endpoint("Collection"))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(listed
            .into_iter()
            .map(|Obj(c)| LibraryCollection {
                id: c.id.to_string(),
                title: c.title,
                item_count: c.item_count,
            })
            .collect())
    }

    /// Series whose text matches `query` (`Search/search`, without chapters and files).
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn search(&self, key: &str, query: &str) -> Result<Vec<SeriesRef>, Failure> {
        let mut url =
            reqwest::Url::parse(&self.endpoint("Search/search")).map_err(|_| Failure("upstream_unavailable"))?;
        url.query_pairs_mut()
            .append_pair("queryString", query)
            .append_pair("includeChapterAndFiles", "false");
        let Obj(found): Obj<Search> = reply(self.http.get(url).header("x-api-key", key).send().await).await?;
        Ok(found
            .series
            .into_iter()
            .map(|Obj(s)| reference(s.series_id, s.library_id, &s.name))
            .collect())
    }

    /// A series' descriptive metadata (`Kavita.metadata` with `KavitaLibraryProvider.seriesMetadata`): genres by title
    /// else name, writers by name else title, and a year or count only when above zero.
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn metadata(&self, key: &str, series: &str) -> Result<SeriesMetadata, Failure> {
        let series = id(series)?;
        let Obj(m): Obj<Metadata> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/metadata")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(SeriesMetadata {
            summary: m.summary,
            genres: m.genres.into_iter().filter_map(|g| g.0.text()).collect(),
            release_year: Some(m.release_year).filter(|y| *y > 0),
            writers: m.writers.into_iter().filter_map(|w| w.0.name.or(w.0.title)).collect(),
            total_count: Some(m.total_count).filter(|n| *n > 0),
        })
    }

    /// Where Kavita's own reader has the account in `book` (`KavitaLibraryProvider.progress`): `None` when it never
    /// opened the book, is on its first page, or Kavita names another book. Unlike [`Kavita::reader_progress`], a
    /// failure reaches the caller, as Kotlin's `readerProgress` lets it: only a malformed reply or a 404 count as no
    /// place.
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn progress(&self, key: &str, book: &str) -> Result<Option<ProgressLocator>, Failure> {
        let chapter = id(book)?;
        let sent = self
            .http
            .get(format!("{}?chapterId={chapter}", self.endpoint("Reader/get-progress")))
            .header("x-api-key", key)
            .send()
            .await;
        let progress = match reply::<Obj<ReaderProgress>>(sent).await {
            Ok(Obj(p)) => p,
            Err(Failure("upstream_contract" | "upstream_not_found")) => return Ok(None),
            Err(other) => return Err(other),
        };
        if (progress.chapter_id != chapter && progress.chapter_id != 0) || progress.page_num <= 0 {
            return Ok(None);
        }
        Ok(Some(ProgressLocator {
            book: book.to_owned(),
            section: Some(progress.page_num),
            anchor: progress.book_scroll_id,
            updated_at: progress.last_modified_utc,
            ..ProgressLocator::default()
        }))
    }
}
