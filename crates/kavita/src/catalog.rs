use crate::watched::Watched as _;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use wordperch_core::reading::kavita::ProgressLocator;
use wordperch_core::utf16;
use wordperch_library_provider_api::{AgeLimit, BookListing, LibrarySection, LinkedAccount, Person, SeriesListing};

mod lists;
mod volumes;

use crate::{Failure, Kavita, VERSION, is_text_whitespace, reply, reply_with_header, time};
pub use wordperch_kavita_api::catalog::{Page, ReadingList, ReadingListItem, Series};

const CATALOG_BODY: &str =
    r#"{"statements":[],"combination":1,"entityType":0,"sortOptions":{"sortField":1,"isAscending":true}}"#;

#[derive(Debug, Clone)]
pub(crate) struct Obj<T>(pub(crate) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Obj<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Only<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Only<T> {
            type Value = T;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
        deserializer.deserialize_map(Only(PhantomData)).map(Obj)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: i32,
    username: String,
    kavita_version: String,
    created_utc: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    age_restriction: Option<Obj<AgeRestriction>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgeRestriction {
    #[serde(default = "no_limit")]
    age_rating: i32,
    #[serde(default = "yes")]
    include_unknowns: bool,
}

const fn no_limit() -> i32 {
    -1
}

const fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Library {
    id: i32,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogSeries {
    id: i32,
    library_id: i32,
    name: String,
    #[serde(default)]
    sort_name: Option<String>,
    #[serde(default)]
    created: String,
    #[serde(default)]
    last_chapter_added: String,
    #[serde(default)]
    last_folder_scanned: String,
    #[serde(default)]
    word_count: i64,
    #[serde(default)]
    pages: i32,
    #[serde(default)]
    pages_read: i32,
    #[serde(default)]
    latest_read_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Metadata {
    #[serde(default)]
    pub(crate) summary: Option<String>,
    #[serde(default)]
    pub(crate) genres: Vec<Obj<Named>>,
    #[serde(default)]
    pub(crate) release_year: i32,
    #[serde(default)]
    pub(crate) writers: Vec<Obj<Named>>,
    #[serde(default)]
    pub(crate) total_count: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pagination {
    pub(crate) total_pages: i32,
    #[serde(default)]
    pub(crate) total_items: Option<i32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SeriesDetail {
    volumes: Vec<Obj<DetailVolume>>,
    chapters: Vec<Obj<DetailChapter>>,
    specials: Vec<Obj<DetailChapter>>,
    storyline_chapters: Vec<Obj<DetailChapter>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DetailVolume {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    min_number: Option<f64>,
    #[serde(default)]
    chapters: Vec<Obj<DetailChapter>>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DetailChapter {
    id: i32,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    title_name: Option<String>,
    #[serde(default)]
    range: Option<String>,
    #[serde(default)]
    min_number: Option<f64>,
    #[serde(default)]
    is_special: bool,
    #[serde(default)]
    pages: i32,
    #[serde(default)]
    pages_read: i32,
    #[serde(default)]
    last_reading_progress_utc: Option<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    writers: Vec<Obj<Writer>>,
    #[serde(default)]
    genres: Vec<Obj<Named>>,
    #[serde(default)]
    age_rating: i32,
    #[serde(default)]
    release_date: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    isbn: Option<String>,
    #[serde(default)]
    word_count: i64,
    #[serde(default)]
    files: Vec<Obj<FileInfo>>,
    #[serde(default)]
    created_utc: Option<String>,
    #[serde(default)]
    created: Option<String>,
    #[serde(default)]
    tags: Vec<Obj<Named>>,
}

#[derive(Deserialize, Clone)]
struct Writer {
    id: i32,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize, Clone)]
pub(crate) struct Named {
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) name: Option<String>,
}

impl Named {
    pub(crate) fn text(self) -> Option<String> {
        self.title.or(self.name)
    }
}

#[derive(Deserialize, Clone)]
struct FileInfo {
    #[serde(default)]
    extension: Option<String>,
}

pub(crate) fn id(value: &str) -> Result<i32, Failure> {
    let digits = value.strip_prefix('+').unwrap_or(value);
    let parsed = (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse::<i32>().ok())
        .flatten();
    parsed.filter(|n| *n > 0).ok_or(Failure("upstream_not_found"))
}

impl Kavita {
    pub async fn linked(&self, key: &str) -> Result<LinkedAccount, Failure> {
        let Obj(account): Obj<Account> = reply(
            self.http
                .get(self.endpoint("Account"))
                .header("x-api-key", key)
                .asked("linked")
                .await,
        )
        .await?;
        if account.id <= 0 || account.username.chars().all(is_text_whitespace) {
            return Err(Failure("upstream_contract"));
        }
        let created = time::creation(&account.created_utc).ok_or(Failure("upstream_contract"))?;
        if account
            .kavita_version
            .strip_prefix('v')
            .unwrap_or(&account.kavita_version)
            != VERSION
        {
            return Err(Failure("upstream_version"));
        }
        Ok(LinkedAccount {
            id: account.id.to_string(),
            name: account.username,
            created_at: created,
            can_download: account.roles.iter().any(|r| r == "Download" || r == "Admin"),
            age_limit: account
                .age_restriction
                .map(|a| a.0)
                .filter(|a| a.age_rating > no_limit())
                .map(|a| AgeLimit {
                    rating: a.age_rating,
                    include_unrated: a.include_unknowns,
                }),
        })
    }

    pub async fn libraries(&self, key: &str) -> Result<Vec<LibrarySection>, Failure> {
        let listed: Vec<Obj<Library>> = reply(
            self.http
                .get(self.endpoint("Library/libraries"))
                .header("x-api-key", key)
                .asked("libraries")
                .await,
        )
        .await?;
        Ok(listed
            .into_iter()
            .map(|Obj(l)| LibrarySection {
                id: l.id.to_string(),
                name: l.name,
            })
            .collect())
    }

    pub async fn catalog_page(&self, key: &str, page: u32, size: u32) -> Result<Page, Failure> {
        let (rows, pagination): (Vec<Obj<CatalogSeries>>, _) = reply_with_header(
            self.http
                .post(format!(
                    "{}?PageNumber={page}&PageSize={size}",
                    self.endpoint("Series/v2")
                ))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(CATALOG_BODY)
                .asked("catalog_page")
                .await,
            "Pagination",
        )
        .await?;
        let pages = match pagination {
            Some(text) => {
                let Obj(info): Obj<Pagination> =
                    serde_json::from_str(&text).map_err(|_| Failure("upstream_contract"))?;
                Some(info.total_pages)
            }
            None => None,
        };
        let more = pages.map_or(usize::try_from(size).is_ok_and(|size| rows.len() == size), |total| {
            i64::from(page) < i64::from(total)
        });
        Ok(Page {
            rows: rows.into_iter().map(|Obj(r)| listing(r)).collect(),
            more,
        })
    }

    pub async fn series_total(&self, key: &str, series: &str) -> Result<Option<i32>, Failure> {
        let series = id(series)?;
        let Obj(metadata): Obj<Metadata> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/metadata")))
                .header("x-api-key", key)
                .asked("series_total")
                .await,
        )
        .await?;
        Ok(Some(metadata.total_count).filter(|n| *n > 0))
    }

    pub async fn books(&self, key: &str, series: &str) -> Result<Vec<BookListing>, Failure> {
        let series = id(series)?;
        let Obj(detail): Obj<SeriesDetail> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/series-detail")))
                .header("x-api-key", key)
                .asked("books")
                .await,
        )
        .await?;
        Ok(order(detail)
            .into_iter()
            .map(|(c, number, volume)| book(c, number, volume))
            .collect())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeriesRow {
    id: i32,
    library_id: i32,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReaderProgress {
    #[serde(default)]
    pub(crate) chapter_id: i32,
    #[serde(default)]
    pub(crate) page_num: i32,
    #[serde(default)]
    pub(crate) book_scroll_id: Option<String>,
    #[serde(default)]
    pub(crate) last_modified_utc: Option<String>,
}

impl Kavita {
    pub async fn series(&self, key: &str, series: &str) -> Result<Series, Failure> {
        let series = id(series)?;
        let Obj(row): Obj<SeriesRow> = reply(
            self.http
                .get(self.endpoint(&format!("Series/{series}")))
                .header("x-api-key", key)
                .asked("series")
                .await,
        )
        .await?;
        Ok(Series {
            id: row.id.to_string(),
            library_id: row.library_id.to_string(),
            name: crate::setup::book_title(&row.name),
        })
    }

    pub async fn reader_progress(&self, key: &str, chapter: &str) -> Option<ProgressLocator> {
        let chapter = id(chapter).ok()?;
        let progress: Obj<ReaderProgress> = reply(
            self.http
                .get(format!("{}?chapterId={chapter}", self.endpoint("Reader/get-progress")))
                .header("x-api-key", key)
                .asked("reader_progress")
                .await,
        )
        .await
        .ok()?;
        let Obj(progress) = progress;
        if progress.chapter_id != chapter && progress.chapter_id != 0 {
            return None;
        }
        (progress.page_num > 0).then_some(ProgressLocator {
            section: Some(progress.page_num),
            anchor: progress.book_scroll_id,
            updated_at: progress.last_modified_utc,
        })
    }
}

fn listing(s: CatalogSeries) -> SeriesListing {
    let revision = if utf16::compare(&s.last_chapter_added, &s.last_folder_scanned).is_ge() {
        s.last_chapter_added
    } else {
        s.last_folder_scanned
    };
    SeriesListing {
        id: s.id.to_string(),
        section: s.library_id.to_string(),
        name: s.name,
        sort_name: s.sort_name,
        created_at: s.created,
        revision,
        word_count: s.word_count,
        pages: s.pages,
        pages_read: s.pages_read,
        last_read_at: s.latest_read_date,
    }
}

fn bounded(n: Option<f64>) -> Option<f64> {
    n.filter(|n| *n > 0.0 && *n < 100_000.0)
}

fn order(detail: SeriesDetail) -> Vec<(DetailChapter, Option<f64>, Option<String>)> {
    let mut volumes: Vec<DetailVolume> = detail.volumes.into_iter().map(|v| v.0).collect();
    volumes.sort_by(|a, b| {
        let key = |v: &DetailVolume| bounded(v.min_number).unwrap_or(f64::MAX);
        key(a).total_cmp(&key(b))
    });
    let mut all = Vec::new();
    for volume in volumes {
        let number = bounded(volume.min_number);
        for Obj(c) in volume.chapters {
            let own = bounded(c.min_number).filter(|_| !c.is_special);
            all.push((c, number.or(own), volume.name.clone()));
        }
    }
    for Obj(c) in detail.chapters.into_iter().chain(detail.storyline_chapters) {
        let number = bounded(c.min_number).filter(|_| !c.is_special);
        all.push((c, number, None));
    }
    for Obj(c) in detail.specials {
        all.push((c, None, None));
    }
    let mut seen = std::collections::HashSet::new();
    all.retain(|(c, _, _)| seen.insert(c.id));
    all
}

fn book(c: DetailChapter, number: Option<f64>, volume_name: Option<String>) -> BookListing {
    BookListing {
        id: c.id.to_string(),
        number,
        volume_name,
        title: c.title,
        title_name: c.title_name,
        range: c.range,
        special: c.is_special,
        pages: c.pages,
        pages_read: c.pages_read,
        last_read_at: c.last_reading_progress_utc,
        summary: c.summary,
        writers: c
            .writers
            .into_iter()
            .map(|Obj(w)| Person {
                id: w.id.to_string(),
                name: w.name,
            })
            .collect(),
        genres: c.genres.into_iter().filter_map(|g| g.0.text()).collect(),
        age_rating: c.age_rating,
        release_date: c.release_date,
        language: c.language,
        isbn: c.isbn,
        word_count: c.word_count,
        formats: c.files.into_iter().map(|f| f.0.extension.unwrap_or_default()).collect(),
        created_at: c.created_utc.or(c.created),
        tags: c.tags.into_iter().filter_map(|t| t.0.text()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_must_be_objects() {
        assert!(serde_json::from_str::<Obj<SeriesDetail>>("[]").is_err());
        assert!(serde_json::from_str::<Obj<SeriesDetail>>("{}").is_ok());
        assert!(serde_json::from_str::<Vec<Obj<Library>>>(r#"[[1,"x"]]"#).is_err());
    }

    #[test]
    fn ids_are_positive_integers() {
        assert_eq!(id("12"), Ok(12));
        assert_eq!(id("+3"), Ok(3));
        for bad in ["0", "-1", "", "x", "99999999999", "1.0"] {
            assert_eq!(id(bad), Err(Failure("upstream_not_found")), "{bad}");
        }
    }

    #[test]
    fn volumes_come_in_number_order_with_loose_chapters_and_specials_after() {
        let Obj(detail): Obj<SeriesDetail> = serde_json::from_str(
            r#"{"volumes":[{"name":"Two","minNumber":2,"chapters":[{"id":2,"minNumber":7}]},
                {"name":"None","minNumber":0,"chapters":[{"id":9,"minNumber":3,"isSpecial":true}]},
                {"name":"One","minNumber":1,"chapters":[{"id":1}]}],
               "chapters":[{"id":5,"minNumber":5},{"id":2}],"storylineChapters":[{"id":6,"minNumber":6,"isSpecial":true}],
               "specials":[{"id":7,"minNumber":1}]}"#,
        )
        .unwrap();
        let got: Vec<(i32, Option<f64>, Option<String>)> =
            order(detail).into_iter().map(|(c, n, v)| (c.id, n, v)).collect();
        assert_eq!(
            got,
            vec![
                (1, Some(1.0), Some("One".into())),
                (2, Some(2.0), Some("Two".into())),
                (9, None, Some("None".into())),
                (5, Some(5.0), None),
                (6, None, None),
                (7, None, None),
            ]
        );
    }
}
