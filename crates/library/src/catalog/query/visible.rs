use std::borrow::Cow;
use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_library_api::catalog::query::{Listed, Scope, resolve, scoped, section};
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::CachedReads as _;

use crate::fitting::NATIVE;

use super::super::sync::sql_list;
use super::{Book, JOINED, Shown, View, lookup};

pub fn view_visible(this: &View) -> String {
    if this.sources.is_empty() {
        return "0".to_owned();
    }
    let clauses = this.sources.iter().map(scope_visible).collect::<Vec<_>>();
    format!("({})", clauses.join(" OR "))
}

pub(crate) fn opened_by(within: Option<&View>) -> String {
    let Some(view) = within else {
        return String::new();
    };
    format!(
        " AND EXISTS (SELECT 1 FROM catalog_series s WHERE s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series AND {})",
        view_visible(view)
    )
}

pub(crate) fn limited(all: &'static str, within: Option<&View>) -> Cow<'static, str> {
    if within.is_none() {
        return Cow::Borrowed(all);
    }
    Cow::Owned(format!("{all}{}", opened_by(within)))
}

fn scope_visible(this: &Scope) -> String {
    let libraries = if this.sections.is_empty() {
        "0".to_owned()
    } else {
        format!(
            "((b.connection_id={} AND s.library_id IN ({})))",
            sql_list(std::slice::from_ref(&this.connection)),
            sql_list(&this.sections)
        )
    };
    let rated = this.age.map_or_else(String::new, |age| {
        format!(
            " AND (b.age_rating BETWEEN 1 AND {}{})",
            age.rating,
            if age.include_unrated {
                " OR b.age_rating <= 0"
            } else {
                ""
            }
        )
    });
    let listed = this.listed.as_ref().map_or_else(String::new, |listed| {
        format!(
            " AND {} AND EXISTS (SELECT 1 FROM catalog_progress p WHERE p.principal_id={} AND p.connection_id=b.connection_id AND p.upstream_series=b.upstream_series AND p.upstream_chapter='0')",
            listing_holds(listed, &this.connection),
            quoted(&listed.reader)
        )
    });
    format!("{libraries}{rated}{listed}")
}

fn quoted(text: &str) -> String {
    sql_list(&[text.to_owned()])
}

fn listing_holds(this: &Listed, connection: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM catalog_sync y WHERE y.principal_id={} AND y.connection_id={} AND y.age_rating={} AND y.include_unrated={})",
        quoted(&this.reader),
        quoted(connection),
        this.limit.rating,
        i32::from(this.limit.include_unrated)
    )
}

pub fn view_visible_books(this: &View, db: &Connection, ids: &[String]) -> rusqlite::Result<Vec<String>> {
    let mut distinct: Vec<&String> = Vec::new();
    for id in ids {
        if !distinct.contains(&id) {
            distinct.push(id);
        }
    }
    let mut seen = Vec::new();
    for chunk in distinct.chunks(400) {
        let marks = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT b.book_id {JOINED} WHERE {} AND b.book_id IN ({marks})",
            view_visible(this)
        );
        let mut statement = db.prepare_cached(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(chunk.iter()), |r| r.get::<_, String>(0))?;
        for row in rows {
            let id = row?;
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
    }
    Ok(seen)
}

pub fn view_whole_books(this: &View, db: &Connection, ids: &[String]) -> rusqlite::Result<Vec<String>> {
    let sql = format!(
        "SELECT b.book_id FROM catalog_book b
         LEFT JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         WHERE b.book_id=? GROUP BY b.book_id HAVING min(coalesce({},0))=1",
        view_visible(this)
    );
    let mut statement = db.prepare_cached(&sql)?;
    let mut whole = Vec::new();
    for id in ids {
        whole.extend(statement.query_row([id], |r| r.get::<_, String>(0)).optional()?);
    }
    Ok(whole)
}

fn scope_of<'a>(this: &'a View, book: &Book) -> Option<&'a Scope> {
    this.sources.iter().find(|source| {
        source
            .sections
            .iter()
            .any(|id| section(&source.connection, id) == book.library_id)
    })
}

pub fn view_permits(this: &View, book: &Book) -> bool {
    scope_of(this, book).is_some_and(|scope| scope.age.is_none_or(|age| age.allows(book.age_rating)))
}

pub fn view_allows(this: &View, db: &Connection, book: &Book) -> rusqlite::Result<bool> {
    if !view_permits(this, book) {
        return Ok(false);
    }
    let Some((scope, listed)) = scope_of(this, book).and_then(|s| Some((s, s.listed.as_ref()?))) else {
        return Ok(true);
    };
    let Some((_, series)) = resolve(&scope.connection, &book.upstream_series) else {
        return Ok(false);
    };
    let found = db.query_row_cached(
        "SELECT 1 FROM catalog_progress WHERE principal_id=?1 AND connection_id=?2 AND upstream_series=?3 AND upstream_chapter='0' AND EXISTS (SELECT 1 FROM catalog_sync y WHERE y.principal_id=?1 AND y.connection_id=?2 AND y.age_rating=?4 AND y.include_unrated=?5)",
        params![listed.reader, scope.connection, series, listed.limit.rating, listed.limit.include_unrated],
        |_| Ok(()),
    );
    Ok(found.optional()?.is_some())
}

pub fn view_shown(this: &View, db: &Connection) -> rusqlite::Result<Shown> {
    let mut shown = Shown::default();
    for scope in &this.sources {
        let Some(listed) = &scope.listed else { continue };
        let found: BTreeSet<String> = db
            .prepare_cached("SELECT upstream_series FROM catalog_progress WHERE principal_id=?1 AND connection_id=?2 AND upstream_chapter='0' AND EXISTS (SELECT 1 FROM catalog_sync y WHERE y.principal_id=?1 AND y.connection_id=?2 AND y.age_rating=?3 AND y.include_unrated=?4)")?
            .query_map(params![listed.reader, scope.connection, listed.limit.rating, listed.limit.include_unrated], |r| {
                Ok(scoped(&scope.connection, &r.get::<_, String>(0)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        shown.limited.push(scope.connection.clone());
        shown.series.extend(found);
    }
    Ok(shown)
}

pub fn view_borrows(this: &View, db: &Connection, lender: &str, book: &str) -> rusqlite::Result<bool> {
    let Some(limit) = this.sources.iter().find_map(|source| source.age) else {
        return Ok(true);
    };
    let copies = lookup::copies_open_to(db, lender, book)?;
    for (connection, copy) in &copies {
        if !copy_borrows(this, db, limit, (connection, copy))? {
            return Ok(false);
        }
    }
    Ok(!copies.is_empty())
}

fn copy_borrows(
    this: &View,
    db: &Connection,
    limit: AgeLimit,
    (connection, book): (&str, &Book),
) -> rusqlite::Result<bool> {
    if !limit.allows(book.age_rating) {
        return Ok(false);
    }
    if connection == NATIVE {
        return Ok(true);
    }
    if scope_of(this, book).is_some() {
        return view_allows(this, db, book);
    }
    let Some((_, series)) = resolve(connection, &book.upstream_series) else {
        return Ok(false);
    };
    let highest: Option<i64> = db.query_row_cached(
        "SELECT max(age_rating) FROM catalog_book WHERE connection_id=? AND upstream_series=?",
        params![connection, series],
        |r| r.get(0),
    )?;
    Ok(highest.is_some_and(|rating| limit.allows(rating)))
}
