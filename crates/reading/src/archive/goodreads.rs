use std::collections::HashMap;
use std::fmt::Write as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::java;

pub(crate) fn cell(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

struct Shelved {
    shelf: &'static str,
    rating: i32,
    read: Option<i64>,
    added: Option<i64>,
}

#[derive(Default)]
struct Listed {
    rows: Vec<(String, Shelved)>,
    index: HashMap<String, usize>,
}

impl Listed {
    fn get_or_put(&mut self, book: String, kind: &'static str) -> Option<&mut Shelved> {
        let count = self.rows.len();
        let index = *self.index.entry(book.clone()).or_insert(count);
        if index == count {
            self.rows.push((
                book,
                Shelved {
                    shelf: kind,
                    rating: 0,
                    read: None,
                    added: None,
                },
            ));
        }
        self.rows.get_mut(index).map(|(_, row)| row)
    }
}

pub fn goodreads(db: &Connection, principal: &str) -> rusqlite::Result<String> {
    let mut rows = Listed::default();
    let mut statement = db.prepare_cached(
        "SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
         WHERE c.principal_id=?",
    )?;
    for book in statement.query_map([principal], |r| r.get::<_, String>(0))? {
        rows.get_or_put(book?, "currently-reading");
    }
    let mut statement = db.prepare_cached(
        "SELECT book_id, mark, at FROM reader_book_mark WHERE principal_id=? AND mark IN ('finished','next')",
    )?;
    let mut marked = statement.query([principal])?;
    while let Some(r) = marked.next()? {
        let Some(row) = rows.get_or_put(r.get(0)?, "to-read") else {
            continue;
        };
        let time: i64 = r.get(2)?;
        if r.get::<_, String>(1)? == "finished" {
            row.shelf = "read";
            row.read = Some(time);
        } else if row.shelf == "to-read" {
            row.added = Some(time);
        }
    }
    let mut statement = db.prepare_cached("SELECT book_id, rating FROM reader_book_rating WHERE principal_id=?")?;
    let mut rated = statement.query([principal])?;
    while let Some(r) = rated.next()? {
        let book: String = r.get(0)?;
        if let Some((_, row)) = rows.index.get(&book).and_then(|&at| rows.rows.get_mut(at)) {
            row.rating = match r.get::<_, String>(1)?.as_str() {
                "loved" => 5,
                "liked" => 4,
                _ => 2,
            };
        }
    }
    goodreads_rows(db, &rows.rows)
}

fn goodreads_rows(db: &Connection, rows: &[(String, Shelved)]) -> rusqlite::Result<String> {
    let day = |t: Option<i64>| {
        t.map_or_else(String::new, |t| {
            java::local_date(t.div_euclid(86_400)).replace('-', "/")
        })
    };
    let mut out = String::from("Title,Author,ISBN,My Rating,Date Read,Date Added,Exclusive Shelf\n");
    let mut statement = db.prepare_cached(
        "SELECT b.title, COALESCE(b.isbn,''), COALESCE((SELECT w.name FROM catalog_writer w WHERE w.connection_id=b.connection_id
           AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter ORDER BY w.position LIMIT 1), '')
         FROM catalog_book b WHERE b.book_id=?
         ORDER BY EXISTS(SELECT 1 FROM private_copy own WHERE own.id=b.copy_id)",
    )?;
    for (book, row) in rows {
        let found = statement
            .query_row(params![book], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })
            .optional()?;
        let Some((title, isbn, author)) = found else { continue };
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{}",
            cell(&title),
            cell(&author),
            cell(&isbn),
            row.rating,
            day(row.read),
            day(row.added.or(row.read)),
            row.shelf
        );
    }
    Ok(out)
}
