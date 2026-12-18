//! The calls behind a reader's library and the catalogue sync (Kotlin `Kavita.account`, `libraries`, `catalogPage`
//! and `books`, with `KavitaLibraryProvider`'s mapping to the library contract).

use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use wordperch_domain::kotlin;
use wordperch_domain::reading::kavita::ProgressLocator;
use wordperch_library_protocol::{AgeLimit, BookListing, LibrarySection, LinkedAccount, Person, SeriesListing};

use crate::{Failure, Kavita, VERSION, is_kotlin_whitespace, reply, reply_with_header, time};

/// `Series/v2`'s body for the catalogue: every series, in Kavita's ID order.
const CATALOG_BODY: &str =
    r#"{"statements":[],"combination":1,"entityType":0,"sortOptions":{"sortField":1,"isAscending":true}}"#;

/// A JSON object read into `T`. Kotlin's decoder refuses an array where an object belongs; serde's derive would
/// read one by position.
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

/// A page of the catalogue: its series, and whether another page follows.
#[derive(Debug, Clone)]
pub struct Page {
    pub rows: Vec<SeriesListing>,
    pub more: bool,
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
    #[serde(default)]
    age_rating: i32,
    #[serde(default = "yes")]
    include_unknowns: bool,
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

/// One of the reader's reading lists (`KavitaReadingList`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingList {
    pub id: i32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub item_count: i32,
    #[serde(default)]
    pub promoted: bool,
    /// Who made it, by account name (`ownerUserName`).
    #[serde(default)]
    pub owner_user_name: Option<String>,
}

/// One book or series on a reading list (`KavitaReadingListItem`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListItem {
    pub id: i32,
    #[serde(default)]
    pub order: i32,
    pub chapter_id: i32,
    pub series_id: i32,
}

/// `KavitaMetadata`: a series' summary, genres, year, writers and expected number of books.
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
    /// `it.title ?: it.name`.
    pub(crate) fn text(self) -> Option<String> {
        self.title.or(self.name)
    }
}

#[derive(Deserialize, Clone)]
struct FileInfo {
    #[serde(default)]
    extension: Option<String>,
}

/// `KavitaLibraryProvider.id`: Kavita's IDs are positive integers; anything else names nothing in this library.
pub(crate) fn id(value: &str) -> Result<i32, Failure> {
    let digits = value.strip_prefix('+').unwrap_or(value);
    let parsed = (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse::<i32>().ok())
        .flatten();
    parsed.filter(|n| *n > 0).ok_or(Failure("upstream_not_found"))
}

impl Kavita {
    /// The account `key` belongs to, with what it may do (`KavitaLibraryProvider.account`): downloads with the
    /// `Download` or `Admin` role, and its age rating when one is set.
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn linked(&self, key: &str) -> Result<LinkedAccount, Failure> {
        let Obj(account): Obj<Account> = reply(
            self.http
                .get(self.endpoint("Account"))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        if account.id <= 0 || account.username.chars().all(is_kotlin_whitespace) {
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
                .filter(|a| a.age_rating > 0)
                .map(|a| AgeLimit {
                    rating: a.age_rating,
                    include_unrated: a.include_unknowns,
                }),
        })
    }

    /// The sections of the library the account may read (`Library/libraries`).
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn libraries(&self, key: &str) -> Result<Vec<LibrarySection>, Failure> {
        let listed: Vec<Obj<Library>> = reply(
            self.http
                .get(self.endpoint("Library/libraries"))
                .header("x-api-key", key)
                .send()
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

    /// A page of every series the account can see, in Kavita's ID order (`catalogPage`).
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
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
                .send()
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
        let more = pages.map_or(rows.len() == size as usize, |total| i64::from(page) < i64::from(total));
        Ok(Page {
            rows: rows.into_iter().map(|Obj(r)| listing(r)).collect(),
            more,
        })
    }

    /// The reader's reading lists, promoted ones included, unsorted (`Kavita.readingLists`).
    ///
    /// # Errors
    /// The contract's code for what went wrong.
    pub async fn reading_lists(&self, key: &str) -> Result<Vec<ReadingList>, Failure> {
        let listed: Vec<Obj<ReadingList>> = reply(
            self.http
                .post(format!(
                    "{}?includePromoted=true&sortByLastModified=false",
                    self.endpoint("ReadingList/lists")
                ))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body("{}")
                .send()
                .await,
        )
        .await?;
        Ok(listed.into_iter().map(|Obj(l)| l).collect())
    }

    /// The items of reading list `list` (`Kavita.readingListItems`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn reading_list_items(&self, key: &str, list: &str) -> Result<Vec<ReadingListItem>, Failure> {
        let list = id(list)?;
        let items: Vec<Obj<ReadingListItem>> = reply(
            self.http
                .get(format!("{}?readingListId={list}", self.endpoint("ReadingList/items")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(items.into_iter().map(|Obj(i)| i).collect())
    }

    /// Makes a reading list named `title` for the account (`Kavita.createReadingList`).
    ///
    /// # Errors
    /// The contract's code for what went wrong.
    pub async fn create_reading_list(&self, key: &str, title: &str) -> Result<ReadingList, Failure> {
        let body = serde_json::json!({ "title": title }).to_string();
        let Obj(list): Obj<ReadingList> = reply(
            self.http
                .post(self.endpoint("ReadingList/create"))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body)
                .send()
                .await,
        )
        .await?;
        Ok(list)
    }

    /// Adds one book of a series (`chapter`) or a whole series to reading list `list` (`Kavita.addToReadingList`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else what Kavita's status says.
    pub async fn add_to_reading_list(
        &self,
        key: &str,
        list: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> Result<(), Failure> {
        let (list, series) = (id(list)?, id(series)?);
        let (route, body) = match chapter.map(id).transpose()? {
            Some(chapter) => (
                "ReadingList/update-by-chapter",
                format!(r#"{{"readingListId":{list},"seriesId":{series},"chapterId":{chapter}}}"#),
            ),
            None => (
                "ReadingList/update-by-series",
                format!(r#"{{"readingListId":{list},"seriesId":{series}}}"#),
            ),
        };
        accepted(
            self.http
                .post(self.endpoint(route))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body)
                .send()
                .await,
        )
    }

    /// Takes item `item` off reading list `list` (`Kavita.removeFromReadingList`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else what Kavita's status says.
    pub async fn remove_from_reading_list(&self, key: &str, list: &str, item: &str) -> Result<(), Failure> {
        let (list, item) = (id(list)?, id(item)?);
        accepted(
            self.http
                .post(self.endpoint("ReadingList/delete-item"))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(format!(r#"{{"readingListId":{list},"readingListItemId":{item}}}"#))
                .send()
                .await,
        )
    }

    /// A series' expected number of books from its metadata, such as a comic's `ComicInfo` Count; `None` when
    /// Kavita doesn't know it (`Kavita.metadata` and `seriesMetadata(...).totalCount`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn series_total(&self, key: &str, series: &str) -> Result<Option<i32>, Failure> {
        let series = id(series)?;
        let Obj(metadata): Obj<Metadata> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/metadata")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(Some(metadata.total_count).filter(|n| *n > 0))
    }

    /// Every book in a series, in reading order, with the metadata Kavita read from each file (`books`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn books(&self, key: &str, series: &str) -> Result<Vec<BookListing>, Failure> {
        let series = id(series)?;
        let Obj(detail): Obj<SeriesDetail> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/series-detail")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(order(detail)
            .into_iter()
            .map(|(c, number, volume)| book(c, number, volume))
            .collect())
    }
}

impl Kavita {
    /// The IDs of a series' books in reading order (`readingOrder`: `Kavita.files`, `Series/volumes`): numbered
    /// volumes by number, then loose chapters and specials, each volume's chapters as Kavita lists them, every ID once.
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn reading_order(&self, key: &str, series: &str) -> Result<Vec<String>, Failure> {
        let series = id(series)?;
        let volumes: Vec<Volume> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/volumes")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(volume_order(volumes).into_iter().map(|(id, _)| id).collect())
    }

    /// A series' books in reading order with each one's own title when Kavita has one (`Kavita.files`, which
    /// `KavitaLibraryProvider.readingOrder` maps to the contract's `BookRef`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn files(&self, key: &str, series: &str) -> Result<Vec<(String, Option<String>)>, Failure> {
        let series = id(series)?;
        let volumes: Vec<Volume> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/volumes")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(volume_order(volumes))
    }
}

/// `KavitaVolume`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Volume {
    chapters: Vec<VolumeChapter>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    min_number: Option<f64>,
}

/// `KavitaChapter`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VolumeChapter {
    id: i32,
    #[serde(default)]
    title_name: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

/// A book's own title (`Kavita.files`): the first of its title name, its volume's name and its title that, trimmed,
/// is not empty and has a letter, as a reader would write it.
fn file_title(chapter: &VolumeChapter, volume: Option<&str>) -> Option<String> {
    [chapter.title_name.as_deref(), volume, chapter.title.as_deref()]
        .into_iter()
        .flatten()
        .map(|t| t.trim_matches(is_kotlin_whitespace))
        .find(|t| !t.is_empty() && t.chars().any(char::is_alphabetic))
        .map(crate::setup::book_title)
}

/// `sortedWith(compareBy({ minNumber == null || <= 0 || >= 100000 }, { minNumber ?: 0 }))`, flattened, distinct by
/// ID: each book's ID and its own title.
fn volume_order(mut volumes: Vec<Volume>) -> Vec<(String, Option<String>)> {
    let loose = |n: Option<f64>| n.is_none_or(|n| n <= 0.0 || n >= 100_000.0);
    volumes.sort_by(|a, b| {
        loose(a.min_number)
            .cmp(&loose(b.min_number))
            .then(a.min_number.unwrap_or(0.0).total_cmp(&b.min_number.unwrap_or(0.0)))
    });
    let mut seen = std::collections::HashSet::new();
    let mut files = Vec::new();
    for volume in volumes {
        for chapter in &volume.chapters {
            if seen.insert(chapter.id) {
                files.push((chapter.id.to_string(), file_title(chapter, volume.name.as_deref())));
            }
        }
    }
    files
}

/// One series as `Series/{id}` reports it (`KavitaSeries`, mapped by `seriesDetail` to the contract's `SeriesRef`): its
/// IDs as text and its name as a reader would write it ([`crate::setup::book_title`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub id: String,
    pub library_id: String,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeriesRow {
    id: i32,
    library_id: i32,
    name: String,
}

/// `KavitaReaderProgress`: where Kavita's own reader has the account in one book.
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
    /// One series the account can see (`seriesDetail`: `Series/{id}`).
    ///
    /// # Errors
    /// `upstream_not_found` for an ID Kavita can't have, else the contract's code for what went wrong.
    pub async fn series(&self, key: &str, series: &str) -> Result<Series, Failure> {
        let series = id(series)?;
        let Obj(row): Obj<SeriesRow> = reply(
            self.http
                .get(self.endpoint(&format!("Series/{series}")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(Series {
            id: row.id.to_string(),
            library_id: row.library_id.to_string(),
            name: crate::setup::book_title(&row.name),
        })
    }

    /// Where Kavita's own reader has the account in book `chapter` (`progress`: `Reader/get-progress`): its page and,
    /// for an EPUB, the scroll anchor. `None` when it hasn't opened the book there, or is on its first page, which
    /// counts as none; also, as Kotlin's `kavitaLiveIn` takes it, whenever Kavita can't be asked or answers anything
    /// else: another book, a malformed reply, an ID Kavita can't have.
    pub async fn reader_progress(&self, key: &str, chapter: &str) -> Option<ProgressLocator> {
        let chapter = id(chapter).ok()?;
        let progress: Obj<ReaderProgress> = reply(
            self.http
                .get(format!("{}?chapterId={chapter}", self.endpoint("Reader/get-progress")))
                .header("x-api-key", key)
                .send()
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

/// `KavitaCatalogSeries.listing()`: the later of Kavita's two change times is the revision.
fn listing(s: CatalogSeries) -> SeriesListing {
    let revision = if kotlin::compare(&s.last_chapter_added, &s.last_folder_scanned).is_ge() {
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

/// A number Kavita uses for a real place in a series: above 0 and below 100000.
fn bounded(n: Option<f64>) -> Option<f64> {
    n.filter(|n| *n > 0.0 && *n < 100_000.0)
}

/// Numbered volumes first, by number, then loose chapters, then specials; each chapter once (`Kavita.books`).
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

/// `Kavita.accepted`: only the status counts. Any failure to exchange, a redirect included, is an unavailable
/// upstream; the body isn't read.
fn accepted(sent: reqwest::Result<reqwest::Response>) -> Result<(), Failure> {
    let Ok(response) = sent else {
        return Err(Failure("upstream_unavailable"));
    };
    match response.status().as_u16() {
        200 | 204 => Ok(()),
        401 => Err(Failure("upstream_key_rejected")),
        403 => Err(Failure("upstream_access_denied")),
        404 => Err(Failure("upstream_not_found")),
        _ => Err(Failure("upstream_unavailable")),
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
    fn the_reading_order_puts_numbered_volumes_first_and_names_each_book_once() {
        let volumes: Vec<Volume> = serde_json::from_str(
            r#"[{"minNumber":0,"chapters":[{"id":9}]},{"minNumber":2,"chapters":[{"id":4},{"id":5}]},
                {"minNumber":100000,"chapters":[{"id":7}]},{"minNumber":1,"chapters":[{"id":3},{"id":4}]},{"chapters":[{"id":8}]}]"#,
        )
        .unwrap();
        let ids: Vec<String> = volume_order(volumes).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["3", "4", "5", "9", "8", "7"]);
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
