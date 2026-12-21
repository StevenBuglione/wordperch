use crate::catalog::{Metadata, Obj, ReaderProgress, id, more};
use crate::service::{encode, get, page_request};
use crate::title::book_title;
use crate::{
    Failure, LibraryCollection, Person, ProgressLocator, SeriesDescription, SeriesFilter, SeriesPage, SeriesRef,
};
use serde::Deserialize;
use serde_json::json;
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

pub(crate) fn series_page(page: i32, size: i32, filter: Option<&SeriesFilter>) -> Result<SeriesPage, Failure> {
    let pair = match filter {
        Some(SeriesFilter::Author(n)) => Some((17, id(n)?)),
        Some(SeriesFilter::Collection(n)) => Some((7, id(n)?)),
        None => None,
    };
    let statements = pair.map_or_else(
        || json!([]),
        |(field, n)| json!([{"comparison":0,"field":field,"value":n.to_string()}]),
    );
    let (rows, info): (Vec<Obj<Row>>, _) = page_request(
        page,
        size,
        json!({"statements":statements,"combination":1,"entityType":0,"sortOptions":{"sortField":2,"isAscending":false}}),
    )?;
    Ok(SeriesPage {
        has_more: more(page, size, rows.len(), info.as_ref()),
        total: info.and_then(|i| i.total_items).filter(|n| *n >= 0),
        rows: rows
            .into_iter()
            .map(|Obj(r)| reference(r.id, r.library_id, &r.name))
            .collect(),
    })
}
pub(crate) fn authors() -> Result<Vec<Person>, Failure> {
    let people: Vec<Obj<People>> = get("Metadata/people-by-role?role=3")?;
    Ok(people
        .into_iter()
        .map(|Obj(p)| Person {
            id: p.id.to_string(),
            name: p.name,
        })
        .collect())
}

pub(crate) fn collections() -> Result<Vec<LibraryCollection>, Failure> {
    let listed: Vec<Obj<Collection>> = get("Collection")?;
    Ok(listed
        .into_iter()
        .map(|Obj(c)| LibraryCollection {
            id: c.id.to_string(),
            title: c.title,
            item_count: c.item_count,
        })
        .collect())
}

pub(crate) fn search(query: &str) -> Result<Vec<SeriesRef>, Failure> {
    let Obj(found): Obj<Search> = get(&format!(
        "Search/search?queryString={}&includeChapterAndFiles=false",
        encode(query)
    ))?;
    Ok(found
        .series
        .into_iter()
        .map(|Obj(s)| reference(s.series_id, s.library_id, &s.name))
        .collect())
}

pub(crate) fn series_metadata(series: &str) -> Result<SeriesDescription, Failure> {
    let Obj(m): Obj<Metadata> = get(&format!("Series/metadata?seriesId={}", id(series)?))?;
    Ok(SeriesDescription {
        summary: m.summary,
        genres: m.genres.into_iter().filter_map(|g| g.0.text()).collect(),
        release_year: Some(m.release_year).filter(|y| *y > 0),
        writers: m.writers.into_iter().filter_map(|w| w.0.name.or(w.0.title)).collect(),
        total_count: Some(m.total_count).filter(|n| *n > 0),
    })
}

pub(crate) fn progress(book: &str) -> Result<Option<ProgressLocator>, Failure> {
    let chapter = id(book)?;
    let progress = match get::<Obj<ReaderProgress>>(&format!("Reader/get-progress?chapterId={chapter}")) {
        Ok(Obj(row)) => row,
        Err(reason) if matches!(reason.as_str(), "upstream_not_found" | "upstream_contract") => return Ok(None),
        Err(reason) => return Err(reason),
    };
    if (progress.chapter_id != chapter && progress.chapter_id != 0) || progress.page_num <= 0 {
        return Ok(None);
    }
    Ok(Some(ProgressLocator {
        book: book.to_owned(),
        section: Some(progress.page_num),
        anchor: progress.book_scroll_id,
        updated_at: progress.last_modified_utc,

        fraction: None,
        locator: None,
    }))
}
