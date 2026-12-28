use std::collections::HashMap;

use rusqlite::Connection;
use wordperch_core::names;

use super::{Genre, JOINED, Query, View, strings, text};

struct Found {
    spellings: HashMap<String, usize>,
    books: Vec<String>,
}

pub fn view_genres(this: &View, db: &Connection) -> rusqlite::Result<Vec<Genre>> {
    let Some(condition) = super::view_condition(this, &Query::default(), &super::Added::default()) else {
        return Ok(Vec::new());
    };
    let mut found: HashMap<String, Found> = HashMap::new();
    let mut statement = db.prepare_cached(&format!(
        "SELECT b.book_id, b.genres {JOINED} WHERE {} AND b.genres<>'[]' ORDER BY {}, b.book_id",
        condition.text,
        super::order::TITLE
    ))?;
    let mut rows = statement.query(rusqlite::params_from_iter(&condition.args))?;
    while let Some(row) = rows.next()? {
        let book: String = row.get(0)?;
        for name in strings(row.get(1)?) {
            let genre = found.entry(name.to_lowercase()).or_insert_with(|| Found {
                spellings: HashMap::new(),
                books: Vec::new(),
            });
            *genre.spellings.entry(name).or_default() += 1;
            if genre.books.last() != Some(&book) {
                genre.books.push(book.clone());
            }
        }
    }
    let mut genres: Vec<Genre> = found
        .into_values()
        .filter_map(|genre| {
            let most = genre
                .spellings
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
            Some(Genre {
                name: most?.0,
                books: genre.books,
            })
        })
        .collect();
    genres.sort_by_cached_key(|genre| (std::cmp::Reverse(genre.books.len()), names::fold(&genre.name)));
    Ok(genres)
}

pub fn genre_spellings(db: &Connection, name: &str) -> rusqlite::Result<Vec<String>> {
    let Some(wanted) = text::genre_name(name).map(|name| name.to_lowercase()) else {
        return Ok(Vec::new());
    };
    let mut spellings: Vec<String> = db
        .prepare_cached("SELECT DISTINCT g.value FROM catalog_book b, json_each(b.genres) g WHERE g.type='text'")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    spellings.retain(|spelling| text::genre_name(spelling).is_some_and(|name| name.to_lowercase() == wanted));
    Ok(spellings)
}
