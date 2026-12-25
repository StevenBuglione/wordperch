use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::Connection;
use wordperch_core::names::Filed;
use wordperch_library_api::catalog::query::scoped;

use super::placements::{Place, Placements};
use super::{Author, Book, Group, Page, Placed, View, view_visible};

struct Member {
    row: i64,
    book: String,
    number: Option<f64>,
    series: Option<Place>,
    own: Place,
    chosen: Option<Place>,
}

#[derive(Default)]
pub(super) struct Credits {
    by: BTreeMap<Place, Vec<Member>>,
    shown: HashMap<i64, Vec<(Place, Place)>>,
}

pub(super) fn credits(this: &View, db: &Connection, placements: &Placements) -> rusqlite::Result<Credits> {
    let sql = format!(
        "WITH near(source, person) AS (
             SELECT connection_id, author_id FROM copy_writer
             UNION SELECT 'native-folders', person_id FROM copy_writer
         )
         SELECT b.rowid, b.book_id, b.number, b.connection_id, b.upstream_series, s.book_count,
             w.connection_id, w.person_id, k.connection_id, k.author_id
         FROM near CROSS JOIN catalog_writer w ON w.connection_id=near.source AND w.person_id=near.person
         CROSS JOIN catalog_book b ON b.connection_id=w.connection_id AND b.upstream_series=w.upstream_series
             AND b.upstream_chapter=w.upstream_chapter
         CROSS JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         LEFT JOIN copy_writer k ON k.copy_id=b.copy_id AND k.person_id=w.person_id
         WHERE {}",
        view_visible(this)
    );
    let mut found: BTreeMap<Place, Vec<Member>> = BTreeMap::new();
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let own: Place = (row.get(6)?, row.get(7)?);
        let at: i64 = row.get(0)?;
        let series: Place = (row.get(3)?, row.get(4)?);
        let member = Member {
            row: at,
            book: row.get(1)?,
            number: row.get(2)?,
            series: placements.series_at(at, &series, row.get(5)?),
            chosen: row.get::<_, Option<String>>(8)?.zip(row.get::<_, Option<String>>(9)?),
            own: own.clone(),
        };
        found.entry(own).or_default().push(member);
    }
    Ok(credited(found))
}

fn credited(mut found: BTreeMap<Place, Vec<Member>>) -> Credits {
    let open: HashSet<Place> = found
        .iter()
        .filter(|(_, members)| members.iter().any(|member| member.chosen.is_none()))
        .map(|(place, _)| place.clone())
        .collect();
    let mut shown: HashMap<i64, Vec<(Place, Place)>> = HashMap::new();
    let mut moving = Vec::new();
    for members in found.values_mut() {
        let (leaving, staying) = std::mem::take(members)
            .into_iter()
            .partition(|member| member.chosen.as_ref().is_some_and(|chosen| open.contains(chosen)));
        *members = staying;
        moving.extend::<Vec<Member>>(leaving);
    }
    if moving.is_empty() {
        return Credits::default();
    }
    for mut member in moving {
        let Some(author) = member.chosen.take() else { continue };
        shown
            .entry(member.row)
            .or_default()
            .push((member.own.clone(), author.clone()));
        found.entry(author).or_default().push(member);
    }
    Credits { by: found, shown }
}

fn name(place: &Place) -> String {
    scoped(&place.0, &place.1)
}

fn slot<'a>(
    books: impl Iterator<Item = (Option<&'a str>, Option<f64>)>,
    series: Option<&str>,
    number: Option<f64>,
) -> Option<usize> {
    let series = series?;
    let mut after = None;
    for (at, (theirs, theirs_number)) in books.enumerate() {
        if theirs != Some(series) {
            continue;
        }
        let first = number
            .zip(theirs_number)
            .is_some_and(|(number, theirs)| number < theirs);
        if first {
            return after.or(Some(at));
        }
        after = Some(at + 1);
    }
    after
}

impl Credits {
    pub(super) fn rows(&self, author: &Place) -> Option<Vec<i64>> {
        if self.shown.is_empty() {
            return None;
        }
        let members = self.by.get(author).filter(|members| !members.is_empty())?;
        Some(members.iter().map(|member| member.row).collect())
    }

    pub(super) fn author_of(&self, row: i64, own: &str) -> Option<String> {
        self.shown
            .get(&row)?
            .iter()
            .find(|(known, _)| name(known) == own)
            .map(|(_, author)| name(author))
    }

    pub(super) fn show(&self, row: i64, book: &mut Book) {
        for (id, _) in &mut book.writers {
            if let Some(author) = self.author_of(row, id) {
                *id = author;
            }
        }
    }

    pub(super) fn moved(&self, row: i64) -> bool {
        self.shown.contains_key(&row)
    }

    pub(super) fn authors(&self, authors: &mut Vec<(Filed, Author)>) {
        if self.shown.is_empty() {
            return;
        }
        let by: HashMap<String, &Vec<Member>> = self.by.iter().map(|(place, members)| (name(place), members)).collect();
        authors.retain_mut(|(_, author)| {
            let Some(members) = by.get(&author.id) else { return true };
            let books: HashSet<&str> = members.iter().map(|member| member.book.as_str()).collect();
            let series: HashSet<&Place> = members.iter().filter_map(|member| member.series.as_ref()).collect();
            author.books = i64::try_from(books.len()).unwrap_or(i64::MAX);
            author.series = i64::try_from(series.len()).unwrap_or(i64::MAX);
            author.cover = books.iter().min().map(|book| (*book).to_owned());
            !books.is_empty()
        });
    }

    pub(super) fn groups(&self, groups: &mut Vec<Group>) {
        if self.shown.is_empty() {
            return;
        }
        let by: HashMap<String, &Vec<Member>> = self.by.iter().map(|(place, members)| (name(place), members)).collect();
        groups.retain_mut(|group| {
            let Some(members) = by.get(&group.id) else { return true };
            regroup(&mut group.books, members);
            !group.books.is_empty()
        });
    }
}

fn regroup(books: &mut Vec<Placed>, members: &[Member]) {
    let known: HashMap<&str, &Member> = members.iter().map(|member| (member.book.as_str(), member)).collect();
    let series = |id: &str| known.get(id).and_then(|member| member.series.as_ref()).map(name);
    books.retain(|book| known.contains_key(book.id.as_str()));
    let mut held: HashSet<String> = books.iter().map(|book| book.id.clone()).collect();
    let mut order: Vec<(Option<String>, Placed)> = std::mem::take(books)
        .into_iter()
        .map(|book| (series(&book.id), book))
        .collect();
    for member in members
        .iter()
        .filter(|member| !held.contains(&member.book))
        .collect::<Vec<_>>()
    {
        if !held.insert(member.book.clone()) {
            continue;
        }
        let own = member.series.as_ref().map(name);
        let numbered = order.iter().map(|(series, book)| (series.as_deref(), book.number));
        let at = slot(numbered, own.as_deref(), member.number).unwrap_or(order.len());
        let placed = Placed {
            id: member.book.clone(),
            number: member.number,
        };
        order.insert(at, (own, placed));
    }
    *books = order.into_iter().map(|(_, book)| book).collect();
}

pub(super) fn arrange(page: &mut Page, moved: &HashSet<String>) {
    let (late, mut rows): (Vec<Book>, Vec<Book>) = std::mem::take(&mut page.rows)
        .into_iter()
        .partition(|book| moved.contains(&book.id));
    for book in late {
        let numbered = rows.iter().map(|book| (in_series(book), book.number));
        let at = slot(numbered, in_series(&book), book.number).unwrap_or(rows.len());
        rows.insert(at, book);
    }
    page.rows = rows;
}

fn in_series(book: &Book) -> Option<&str> {
    (book.series_books > 1).then_some(book.upstream_series.as_str())
}

#[cfg(test)]
mod tests {
    use super::slot;

    #[test]
    fn a_book_takes_its_place_among_the_books_of_its_series() {
        let books = [
            (Some("a"), Some(1.0)),
            (Some("a"), Some(3.0)),
            (Some("b"), Some(1.0)),
            (None, None),
        ];
        let at = |series, number| slot(books.into_iter(), series, number);
        assert_eq!(at(Some("a"), Some(0.5)), Some(0));
        assert_eq!(at(Some("a"), Some(2.0)), Some(1));
        assert_eq!(at(Some("a"), Some(4.0)), Some(2));
        assert_eq!(at(Some("a"), None), Some(2));
        assert_eq!(at(Some("b"), Some(2.0)), Some(3));
        assert_eq!(at(Some("c"), Some(1.0)), None);
        assert_eq!(at(None, Some(1.0)), None);
    }
}
