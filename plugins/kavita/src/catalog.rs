use std::marker::PhantomData;

use crate::service::{get, page_request};
use crate::wordperch::plugin::library_types::{AgeLimit, SeriesListing};
use crate::{
    BookListing, CONTRACT, CatalogPage, Failure, LibraryInstallation, LibrarySection, LinkedAccount, Person, SeriesRef,
    VERSION, is_text_whitespace, time,
};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::json;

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
    parsed.filter(|n| *n > 0).ok_or("upstream_not_found".into())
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

fn verified() -> Result<Account, Failure> {
    let Obj(account): Obj<Account> = get("Account")?;
    if account.id <= 0 || account.username.chars().all(is_text_whitespace) {
        return Err(CONTRACT.into());
    }
    if account
        .kavita_version
        .strip_prefix('v')
        .unwrap_or(&account.kavita_version)
        != VERSION
    {
        return Err("upstream_version".into());
    }
    Ok(account)
}
pub(crate) fn installation() -> Result<LibraryInstallation, Failure> {
    let account = verified()?;
    let administrator = account.roles.iter().any(|r| r == "Admin");
    let install_id = if administrator {
        let info: serde_json::Value = get("Server/server-info-slim")?;
        let id = info
            .get("installId")
            .and_then(serde_json::Value::as_str)
            .ok_or(CONTRACT)?;
        if !(4..=128).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(CONTRACT.into());
        }
        Some(id.to_owned())
    } else {
        None
    };
    Ok(LibraryInstallation {
        install_id,
        version: account.kavita_version,
        administrator,
    })
}
pub(crate) fn account() -> Result<LinkedAccount, Failure> {
    let account = verified()?;
    let created = time::creation(&account.created_utc).ok_or(CONTRACT)?;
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

pub(crate) fn libraries() -> Result<Vec<LibrarySection>, Failure> {
    let listed: Vec<Obj<Library>> = get("Library/libraries")?;
    Ok(listed
        .into_iter()
        .map(|Obj(l)| LibrarySection {
            id: l.id.to_string(),
            name: l.name,
        })
        .collect())
}

pub(crate) fn catalog(page: i32, size: i32) -> Result<CatalogPage, Failure> {
    let (rows, info): (Vec<Obj<CatalogSeries>>, _) = page_request(
        page,
        size,
        json!({"statements":[],"combination":1,"entityType":0,"sortOptions":{"sortField":1,"isAscending":true}}),
    )?;
    let has_more = more(page, size, rows.len(), info.as_ref());
    Ok(CatalogPage {
        rows: rows.into_iter().map(|Obj(s)| listing(s)).collect(),
        has_more,
    })
}
pub(crate) fn more(page: i32, size: i32, count: usize, info: Option<&Pagination>) -> bool {
    info.map_or(usize::try_from(size).is_ok_and(|n| n == count), |i| {
        page < i.total_pages
    })
}
pub(crate) fn series_detail(series: &str) -> Result<SeriesRef, Failure> {
    let Obj(row): Obj<SeriesRow> = get(&format!("Series/{}", id(series)?))?;
    Ok(SeriesRef {
        id: row.id.to_string(),
        section: row.library_id.to_string(),
        name: row.name,
    })
}
pub(crate) fn books(series: &str) -> Result<Vec<BookListing>, Failure> {
    let Obj(detail): Obj<SeriesDetail> = get(&format!("Series/series-detail?seriesId={}", id(series)?))?;
    Ok(order(detail).into_iter().map(|(c, n, v)| book(c, n, v)).collect())
}
fn listing(s: CatalogSeries) -> SeriesListing {
    let revision = if s
        .last_chapter_added
        .encode_utf16()
        .cmp(s.last_folder_scanned.encode_utf16())
        .is_ge()
    {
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
