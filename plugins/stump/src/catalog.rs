use crate::service::{Fields as _, page_count, query, request};
use crate::wordperch::plugin::library_types::{AgeLimit, SeriesListing};
use crate::{
    CONTRACT, CatalogPage, Failure, LibraryCollection, LibraryInstallation, LibrarySection, LinkedAccount, Person,
    SeriesDescription, SeriesFilter, SeriesPage, SeriesRef, UNSUPPORTED,
};
use serde_json::{Value, json};

fn me() -> Result<Value, Failure> {
    let user = query(
        "{me{id username createdAt isServerOwner isLocked permissions ageRestriction{age restrictOnUnset}}}",
        &json!({}),
        "me",
    )?;
    if user.get("isLocked") != Some(&Value::Bool(false)) {
        return Err("upstream_key_rejected".into());
    }
    Ok(user)
}

pub(crate) fn installation() -> Result<LibraryInstallation, Failure> {
    let user = me()?;
    let version = request("lookup", "api/v2/version", None, Some(&json!({})))?.required("semver")?;
    if version != "0.1.16" {
        return Err("upstream_version".into());
    }
    let administrator = user.get("isServerOwner") == Some(&Value::Bool(true));
    let install_id = administrator.then(|| user.required("id")).transpose()?;
    Ok(LibraryInstallation {
        install_id,
        version,
        administrator,
    })
}

pub(crate) fn account() -> Result<LinkedAccount, Failure> {
    let user = me()?;
    let can_download = user.get("isServerOwner") == Some(&Value::Bool(true))
        || user.strings("permissions").iter().any(|p| p == "DOWNLOAD_FILE");
    let age_limit = match user.get("ageRestriction") {
        Some(age) if !age.is_null() => Some(AgeLimit {
            rating: age.number("age").ok_or(CONTRACT)?,
            include_unrated: age.get("restrictOnUnset") == Some(&Value::Bool(false)),
        }),
        _ => None,
    };
    Ok(LinkedAccount {
        id: user.required("id")?,
        name: user.required("username")?,
        created_at: user.required("createdAt")?,
        age_limit,
        can_download,
    })
}

pub(crate) fn libraries() -> Result<Vec<LibrarySection>, Failure> {
    let reply = query(
        "{libraries(orderBy:[],pagination:{none:{unpaginated:true}}){nodes{id name}}}",
        &json!({}),
        "libraries",
    )?;
    reply
        .list("nodes")?
        .iter()
        .map(|l| {
            Ok(LibrarySection {
                id: l.required("id")?,
                name: l.required("name")?,
            })
        })
        .collect()
}

const PAGE: &str = "query Books($page:Int!,$size:Int!,$filter:SeriesFilterInput!){series(filter:$filter,orderBy:[{series:{field:ID,direction:ASC}}],pagination:{offset:{page:$page,pageSize:$size,zeroBased:false}}){nodes{id libraryId name createdAt updatedAt} pageInfo{... on OffsetPaginationInfo{totalPages totalItems}}}}";

fn rows(page: i32, size: i32, filter: &Value) -> Result<Value, Failure> {
    if page < 1 || size < 1 {
        return Err(CONTRACT.into());
    }
    query(PAGE, &json!({"page":page,"size":size,"filter":filter}), "series")
}

fn reference(s: &Value) -> Result<SeriesRef, Failure> {
    Ok(SeriesRef {
        id: s.required("id")?,
        name: s.required("name")?,
        section: s.required("libraryId")?,
    })
}

fn listing(s: &Value) -> Result<SeriesListing, Failure> {
    let row = reference(s)?;
    let created_at = s.required("createdAt")?;
    let revision = s.text("updatedAt").unwrap_or_else(|| created_at.clone());
    Ok(SeriesListing {
        id: row.id,
        name: row.name,
        section: row.section,
        created_at,
        revision,
        sort_name: None,
        word_count: 0,
        pages: 0,
        pages_read: 0,
        last_read_at: None,
    })
}

pub(crate) fn catalog(page: i32, size: i32) -> Result<CatalogPage, Failure> {
    let answer = rows(page, size, &json!({}))?;
    Ok(CatalogPage {
        rows: answer.list("nodes")?.iter().map(listing).collect::<Result<_, _>>()?,
        has_more: page_count(&answer, page)?.0,
    })
}

fn author_page(name: &str, page: i32, size: i32) -> Result<SeriesPage, Failure> {
    let author = query(
        "query ByName($name:String!){authorByName(name:$name){books{series{id name libraryId}}}}",
        &json!({"name":name}),
        "authorByName",
    )?;
    let mut seen = std::collections::BTreeMap::new();
    for row in author.list("books")? {
        if let Some(s) = row.get("series").filter(|s| !s.is_null()) {
            let item = reference(s)?;
            seen.insert(item.id.clone(), item);
        }
    }
    let start = usize::try_from((page - 1).saturating_mul(size)).map_err(|_| CONTRACT)?;
    let length = usize::try_from(size).map_err(|_| CONTRACT)?;
    let total = i32::try_from(seen.len()).ok();
    Ok(SeriesPage {
        has_more: start.saturating_add(length) < seen.len(),
        total,
        rows: seen.into_values().skip(start).take(length).collect(),
    })
}

pub(crate) fn series_page(page: i32, size: i32, filter: Option<&SeriesFilter>) -> Result<SeriesPage, Failure> {
    if page < 1 || size < 1 {
        return Err(CONTRACT.into());
    }
    match filter {
        Some(SeriesFilter::Author(name)) => return author_page(name, page, size),
        Some(SeriesFilter::Collection(_)) => return Err(UNSUPPORTED.into()),
        None => {}
    }
    let answer = rows(page, size, &json!({}))?;
    let (has_more, total) = page_count(&answer, page)?;
    Ok(SeriesPage {
        rows: answer.list("nodes")?.iter().map(reference).collect::<Result<_, _>>()?,
        has_more,
        total: Some(total),
    })
}
fn detail(series: &str) -> Result<Value, Failure> {
    query(
        "query Series($id:ID!){seriesById(id:$id){id libraryId name mediaCount description metadata{writers genres summary year totalIssues}}}",
        &json!({"id":series}),
        "seriesById",
    )
}
pub(crate) fn series_detail(series: &str) -> Result<SeriesRef, Failure> {
    reference(&detail(series)?)
}

pub(crate) fn series_metadata(series: &str) -> Result<SeriesDescription, Failure> {
    let data = detail(series)?;
    let row = data.get("metadata").unwrap_or(&Value::Null);
    Ok(SeriesDescription {
        writers: row.strings("writers"),
        genres: row.strings("genres"),
        summary: row.text("summary").or_else(|| data.text("description")),
        release_year: row.number("year"),
        total_count: row.number("totalIssues").or_else(|| data.number("mediaCount")),
    })
}

pub(crate) fn search(term: &str) -> Result<Vec<SeriesRef>, Failure> {
    let answer = rows(1, 100, &json!({"name":{"contains":term}}))?;
    answer.list("nodes")?.iter().map(reference).collect()
}
pub(crate) fn authors() -> Result<Vec<Person>, Failure> {
    let data = query(
        "{authors(pagination:{none:{unpaginated:true}}){nodes{name}}}",
        &json!({}),
        "authors",
    )?;
    data.list("nodes")?
        .iter()
        .map(|row| {
            let name = row.required("name")?;
            Ok(Person {
                id: name.clone(),
                name: Some(name),
            })
        })
        .collect()
}
pub(crate) fn collections() -> Result<Vec<LibraryCollection>, Failure> {
    Err(UNSUPPORTED.into())
}
