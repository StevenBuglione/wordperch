use crate::service::{Fields as _, id, page_count, query, request};
use crate::{BookListing, BookRef, CONTRACT, ContentReceipt, CoverImage, Failure, MISSING, Person, ProgressLocator};
use base64::Engine as _;
use serde_json::{Value, json};

const MEDIA: &str = "query Media($series:String!,$page:Int!){media(filter:{seriesId:{eq:$series}},orderBy:[{media:{field:NAME,direction:ASC}},{media:{field:ID,direction:ASC}}],pagination:{offset:{page:$page,pageSize:100,zeroBased:false}}){nodes{id name resolvedName extension createdAt pages seriesId metadata{number volume title writers genres summary ageRating year language identifierIsbn} tags{name} readProgress{page updatedAt}} pageInfo{... on OffsetPaginationInfo{totalPages totalItems}}}}";

fn decimal(row: &Value, key: &str) -> Option<f64> {
    let value = row.get(key)?;
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
        .filter(|n| n.is_finite())
}

fn book(row: &Value) -> Result<BookListing, Failure> {
    let meta = row.get("metadata").unwrap_or(&Value::Null);
    let progress = row.get("readProgress").unwrap_or(&Value::Null);
    let writers = meta
        .strings("writers")
        .into_iter()
        .map(|name| Person {
            id: name.clone(),
            name: Some(name),
        })
        .collect();
    let tags = row.list("tags")?.iter().filter_map(|tag| tag.text("name")).collect();
    let title = meta
        .text("title")
        .or_else(|| row.text("resolvedName"))
        .or_else(|| row.text("name"));
    let format = row.required("extension")?;
    Ok(BookListing {
        id: row.required("id")?,
        number: decimal(meta, "number"),
        volume_name: meta.number("volume").map(|n| n.to_string()),
        title_name: title.clone(),
        title,
        range: None,
        special: false,
        pages: row.number("pages").unwrap_or(0),
        pages_read: progress.number("page").unwrap_or(0),
        last_read_at: progress.text("updatedAt"),
        summary: meta.text("summary"),
        writers,
        genres: meta.strings("genres"),
        age_rating: meta.number("ageRating").unwrap_or(0),
        release_date: meta.number("year").map(|year| year.to_string()),
        language: meta.text("language"),
        isbn: meta.text("identifierIsbn"),
        word_count: 0,
        formats: vec![format!(".{}", format.trim_start_matches('.').to_ascii_lowercase())],
        created_at: row.text("createdAt"),
        tags,
    })
}

pub(crate) fn books(series: &str) -> Result<Vec<BookListing>, Failure> {
    let mut found = Vec::new();
    for page in 1..=30 {
        let reply = query(MEDIA, &json!({"series":series,"page":page}), "media")?;
        for row in reply.list("nodes")? {
            if row.required("seriesId")? != series {
                return Err(CONTRACT.into());
            }
            found.push(book(row)?);
        }
        if !page_count(&reply, page)?.0 {
            found.sort_by(|a, b| a.number.unwrap_or(f64::MAX).total_cmp(&b.number.unwrap_or(f64::MAX)));
            return Ok(found);
        }
    }
    Err("upstream_unavailable".into())
}

pub(crate) fn reading_order(series: &str) -> Result<Vec<BookRef>, Failure> {
    Ok(books(series)?
        .into_iter()
        .map(|b| BookRef {
            id: b.id,
            title: b.title,
        })
        .collect())
}

fn detail(book: &str) -> Result<Value, Failure> {
    query(
        "query Position($id:ID!){mediaById(id:$id){id seriesId readProgress{page percentageCompleted updatedAt locator{href locations{totalProgression}}}}}",
        &json!({"id":book}),
        "mediaById",
    )
}

pub(crate) fn progress(book: &str) -> Result<Option<ProgressLocator>, Failure> {
    let data = detail(book)?;
    let Some(cursor) = data.get("readProgress").filter(|c| !c.is_null()) else {
        return Ok(None);
    };
    let location = cursor.get("locator").filter(|l| !l.is_null());
    let fraction = location
        .and_then(|l| l.get("locations"))
        .and_then(|l| decimal(l, "totalProgression"))
        .or_else(|| decimal(cursor, "percentageCompleted").map(|p| p / 100.0))
        .filter(|p| (0.0..=1.0).contains(p));
    Ok(Some(ProgressLocator {
        book: book.to_owned(),
        section: cursor.number("page"),
        anchor: location.and_then(|l| l.text("href")),
        fraction,
        locator: location.map(Value::to_string),
        updated_at: cursor.text("updatedAt"),
    }))
}

pub(crate) fn cover(series: &str, book: Option<&str>) -> Result<CoverImage, Failure> {
    let path = if let Some(book) = book {
        if detail(book)?.required("seriesId")? != series {
            return Err(MISSING.into());
        }
        format!("api/v2/media/{}/thumbnail", id(book)?)
    } else {
        crate::catalog::series_detail(series)?;
        format!("api/v2/series/{}/thumbnail", id(series)?)
    };
    let data = request("image", &path, None, None)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.required("data")?)
        .map_err(|_| CONTRACT)?;
    Ok(CoverImage {
        type_: data.required("mime")?,
        bytes,
    })
}
pub(crate) fn content(book: &str, limit: i64) -> Result<ContentReceipt, Failure> {
    if !crate::catalog::account()?.can_download {
        return Err("download_denied".into());
    }
    detail(book)?;
    let path = format!("api/v2/media/{}/file", id(book)?);
    let reply = request("download", &path, Some(book), None).map_err(|e| match e.as_str() {
        "upstream_access_denied" => "download_denied".into(),
        "upstream_not_found" => "book_not_found".into(),
        _ => e,
    })?;
    let bytes = reply.get("size").and_then(Value::as_i64).ok_or(CONTRACT)?;
    if bytes > limit {
        return Err("epub_size_limit".into());
    }
    Ok(ContentReceipt {
        bytes,
        sha256: reply.required("sha256")?,
        declared_bytes: reply.get("declared").and_then(Value::as_i64),
    })
}
