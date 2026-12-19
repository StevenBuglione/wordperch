use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use wordperch_library_provider_api::{LibraryCollection, Person, ProgressLocator, SeriesMetadata, SeriesRef};

use crate::catalog::{Metadata, Obj, Pagination, ReaderProgress, id};
use crate::setup::book_title;
use crate::{Failure, Kavita, reply, reply_with_header};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesPage {
    pub rows: Vec<SeriesRef>,
    pub more: bool,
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
