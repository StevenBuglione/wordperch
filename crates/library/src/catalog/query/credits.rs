use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, Params};
use wordperch_core::names::Filed;
use wordperch_library_api::catalog::query::scoped;

use super::placements::{Place, Placements};
use super::{Author, Book, Group, JOINED_BY_BOOK, Page, Placed, View, view_visible};

struct Link {
    row: i64,
    book: String,
    number: Option<f64>,
    upstream: Place,
    counted: bool,
    series: Option<Place>,
    own: Place,
    author: Place,
}

#[derive(Default)]
pub(super) struct Credits {
    links: Vec<Link>,
    by_row: HashMap<i64, Vec<usize>>,
    names: HashMap<Place, String>,
}

struct Kept {
    row: i64,
    book: String,
    counted: bool,
}

struct Written<'a> {
    db: &'a Connection,
    visible: String,
    linked: HashSet<(i64, Place)>,
}

const OF_A_BOOK: &str = "w.connection_id=? AND w.person_id=? AND b.book_id=?";
const OF_A_SERIES: &str = "w.connection_id=? AND +w.person_id=? AND w.upstream_series=?";
const BY_PERSON: &str = "INDEXED BY catalog_writer_person";
const OF_ANYTHING: &str = "w.connection_id=? AND w.person_id=?";

impl<'a> Written<'a> {
    fn new(this: &View, db: &'a Connection, links: &[Link]) -> Self {
        Self {
            db,
            visible: view_visible(this),
            linked: links.iter().map(|link| (link.row, link.own.clone())).collect(),
        }
    }

    fn sql(&self, of: &str) -> String {
        let from = if of == OF_A_BOOK {
            format!(
                "{JOINED_BY_BOOK} CROSS JOIN catalog_writer w ON w.connection_id=b.connection_id
                     AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter"
            )
        } else {
            let index = if of == OF_ANYTHING { BY_PERSON } else { "" };
            format!(
                "FROM catalog_writer w {index} CROSS JOIN catalog_book b ON b.connection_id=w.connection_id
                     AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
                 CROSS JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series"
            )
        };
        format!(
            "SELECT b.rowid, b.book_id, s.book_count > 1 {from} WHERE {of} AND {}",
            self.visible
        )
    }

    fn kept<T>(
        &self,
        author: &Place,
        of: &str,
        args: impl Params,
        mut pick: impl FnMut(Kept) -> Option<T>,
    ) -> rusqlite::Result<Option<T>> {
        let mut statement = self.db.prepare_cached(&self.sql(of))?;
        let mut rows = statement.query(args)?;
        while let Some(row) = rows.next()? {
            let kept = Kept {
                row: row.get(0)?,
                book: row.get(1)?,
                counted: row.get(2)?,
            };
            if self.linked.contains(&(kept.row, author.clone())) {
                continue;
            }
            let picked = pick(kept);
            if picked.is_some() {
                return Ok(picked);
            }
        }
        Ok(None)
    }

    fn holds(&self, author: &Place, book: &str) -> rusqlite::Result<bool> {
        let found = self.kept(author, OF_A_BOOK, (&author.0, &author.1, book), Some)?;
        Ok(found.is_some())
    }

    fn counts(&self, author: &Place, series: &Place) -> rusqlite::Result<bool> {
        if author.0 != series.0 {
            return Ok(false);
        }
        let args = (&author.0, &author.1, &series.1);
        let found = self.kept(author, OF_A_SERIES, args, |kept| kept.counted.then_some(()))?;
        Ok(found.is_some())
    }

    fn within(&self, author: &Place, series: &Place) -> rusqlite::Result<HashSet<String>> {
        let mut books = HashSet::new();
        if author.0 == series.0 {
            self.kept(author, OF_A_SERIES, (&author.0, &author.1, &series.1), |kept| {
                books.insert(kept.book);
                None::<()>
            })?;
        }
        Ok(books)
    }

    fn has_any(&self, author: &Place) -> rusqlite::Result<bool> {
        let found = self.kept(author, OF_ANYTHING, (&author.0, &author.1), Some)?;
        Ok(found.is_some())
    }

    fn name(&self, author: &Place) -> rusqlite::Result<String> {
        self.db
            .prepare_cached("SELECT name FROM catalog_writer WHERE connection_id=? AND person_id=? LIMIT 1")?
            .query_row([&author.0, &author.1], |row| row.get(0))
    }

    fn first(&self, author: &Place) -> rusqlite::Result<Option<String>> {
        let mut first: Option<String> = None;
        self.kept(author, OF_ANYTHING, (&author.0, &author.1), |kept| {
            if first.as_ref().is_none_or(|book| kept.book < *book) {
                first = Some(kept.book);
            }
            None::<()>
        })?;
        Ok(first)
    }
}

fn linked(this: &View, db: &Connection, placements: &Placements) -> rusqlite::Result<Vec<Link>> {
    let sql = format!(
        "SELECT b.rowid, b.book_id, b.number, b.connection_id, b.upstream_series, s.book_count,
             k.person_id, k.connection_id, k.author_id
         FROM shown_writer k CROSS JOIN catalog_book b ON b.copy_id=k.copy_id
         CROSS JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         CROSS JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
             AND w.upstream_chapter=b.upstream_chapter AND w.person_id=k.person_id
         WHERE {} ORDER BY b.upstream_series, b.number, b.rowid",
        view_visible(this)
    );
    db.prepare_cached(&sql)?
        .query_map([], |row| {
            let at: i64 = row.get(0)?;
            let upstream: Place = (row.get(3)?, row.get(4)?);
            let books: i64 = row.get(5)?;
            Ok(Link {
                row: at,
                book: row.get(1)?,
                number: row.get(2)?,
                series: placements.series_at(at, &upstream, books),
                counted: books > 1,
                own: (upstream.0.clone(), row.get(6)?),
                author: (row.get(7)?, row.get(8)?),
                upstream,
            })
        })?
        .collect()
}

pub(super) fn credits(this: &View, db: &Connection, placements: &Placements) -> rusqlite::Result<Credits> {
    let mut links = linked(this, db, placements)?;
    if links.is_empty() {
        return Ok(Credits::default());
    }
    let written = Written::new(this, db, &links);
    let mut names: HashMap<Place, String> = HashMap::new();
    let mut closed: HashSet<Place> = HashSet::new();
    for link in &links {
        if names.contains_key(&link.author) || closed.contains(&link.author) {
            continue;
        }
        if written.has_any(&link.author)? {
            names.insert(link.author.clone(), written.name(&link.author)?);
        } else {
            closed.insert(link.author.clone());
        }
    }
    links.retain(|link| names.contains_key(&link.author));
    let mut by_row: HashMap<i64, Vec<usize>> = HashMap::new();
    for (at, link) in links.iter().enumerate() {
        by_row.entry(link.row).or_default().push(at);
    }
    Ok(Credits { links, by_row, names })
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

pub(super) fn once(writers: &mut Vec<(String, String)>) {
    let mut seen = HashSet::new();
    writers.retain(|(id, _)| seen.insert(id.clone()));
}

fn many(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

pub(super) struct Rows {
    pub(super) arriving: Vec<i64>,
    pub(super) leaving: Vec<i64>,
}

impl Credits {
    fn arriving(&self) -> BTreeMap<String, Vec<&Link>> {
        let mut found: BTreeMap<String, Vec<&Link>> = BTreeMap::new();
        for link in &self.links {
            found.entry(name(&link.author)).or_default().push(link);
        }
        found
    }

    fn leaving(&self) -> BTreeMap<String, Vec<&Link>> {
        let mut found: BTreeMap<String, Vec<&Link>> = BTreeMap::new();
        for link in &self.links {
            found.entry(name(&link.own)).or_default().push(link);
        }
        found
    }

    pub(super) fn rows(&self, this: &View, db: &Connection, author: &Place) -> rusqlite::Result<Option<Rows>> {
        let rows = |links: Vec<&Link>| links.into_iter().map(|link| link.row).collect::<Vec<_>>();
        let found = Rows {
            arriving: rows(self.links.iter().filter(|link| link.author == *author).collect()),
            leaving: rows(self.links.iter().filter(|link| link.own == *author).collect()),
        };
        if found.arriving.is_empty() && found.leaving.is_empty() {
            return Ok(None);
        }
        let left = !found.arriving.is_empty() || Written::new(this, db, &self.links).has_any(author)?;
        Ok(left.then_some(found))
    }

    pub(super) fn author_of(&self, row: i64, own: &str) -> Option<(String, String)> {
        let link = self
            .by_row
            .get(&row)?
            .iter()
            .filter_map(|at| self.links.get(*at))
            .find(|link| name(&link.own) == own)
?;
        Some((name(&link.author), self.names.get(&link.author)?.clone()))
    }

    pub(super) fn show(&self, row: i64, book: &mut Book) {
        for writer in &mut book.writers {
            if let Some(author) = self.author_of(row, &writer.0) {
                *writer = author;
            }
        }
        once(&mut book.writers);
    }

    pub(super) fn moved(&self, row: i64) -> bool {
        self.by_row.contains_key(&row)
    }

    pub(super) fn authors(
        &self,
        this: &View,
        db: &Connection,
        authors: &mut Vec<(Filed, Author)>,
    ) -> rusqlite::Result<()> {
        if self.links.is_empty() {
            return Ok(());
        }
        let written = Written::new(this, db, &self.links);
        let (arriving, leaving) = (self.arriving(), self.leaving());
        for (_, author) in authors.iter_mut() {
            if let Some(links) = leaving.get(&author.id) {
                without(&written, links, author)?;
            }
            if let Some(links) = arriving.get(&author.id) {
                with(&written, links, author)?;
            }
        }
        authors.retain(|(_, author)| author.books > 0);
        Ok(())
    }

    pub(super) fn groups(&self, this: &View, db: &Connection, groups: &mut Vec<Group>) -> rusqlite::Result<()> {
        if self.links.is_empty() {
            return Ok(());
        }
        let written = Written::new(this, db, &self.links);
        let (arriving, leaving) = (self.arriving(), self.leaving());
        for group in groups.iter_mut() {
            if let Some(links) = leaving.get(&group.id) {
                parted(&written, links, &mut group.books)?;
            }
        }
        for group in groups.iter_mut() {
            if let Some(links) = arriving.get(&group.id) {
                joined(&written, links, &mut group.books)?;
            }
        }
        groups.retain(|group| !group.books.is_empty());
        Ok(())
    }
}

fn without(written: &Written<'_>, links: &[&Link], author: &mut Author) -> rusqlite::Result<()> {
    let mut books: HashMap<&str, &Link> = HashMap::new();
    let mut series: HashMap<&Place, &Link> = HashMap::new();
    for link in links {
        books.insert(&link.book, link);
        if link.counted {
            series.insert(&link.upstream, link);
        }
    }
    let mut gone = HashSet::new();
    for (book, link) in books {
        if !written.holds(&link.own, book)? {
            gone.insert(book);
        }
    }
    for (place, link) in series {
        if !written.counts(&link.own, place)? {
            author.series -= 1;
        }
    }
    author.books -= many(gone.len());
    let cover_left = author.cover.as_deref().is_some_and(|cover| gone.contains(cover));
    if let Some(link) = links.first().filter(|_| cover_left) {
        author.cover = written.first(&link.own)?;
    }
    Ok(())
}

fn with(written: &Written<'_>, links: &[&Link], author: &mut Author) -> rusqlite::Result<()> {
    let books: HashMap<&str, &Link> = links.iter().map(|link| (link.book.as_str(), *link)).collect();
    let series: HashMap<&Place, &Link> = links
        .iter()
        .filter_map(|link| Some((link.series.as_ref()?, *link)))
        .collect();
    for (book, link) in books {
        if written.holds(&link.author, book)? {
            continue;
        }
        author.books += 1;
        if author.cover.as_deref().is_none_or(|cover| book < cover) {
            author.cover = Some(book.to_owned());
        }
    }
    for (place, link) in series {
        if !written.counts(&link.author, place)? {
            author.series += 1;
        }
    }
    Ok(())
}

fn parted(written: &Written<'_>, links: &[&Link], books: &mut Vec<Placed>) -> rusqlite::Result<()> {
    for link in links {
        if !written.holds(&link.own, &link.book)? {
            books.retain(|book| book.id != link.book);
        }
    }
    Ok(())
}

fn joined(written: &Written<'_>, links: &[&Link], books: &mut Vec<Placed>) -> rusqlite::Result<()> {
    let mut placed: HashMap<String, &Place> = HashMap::new();
    let mut known: HashMap<&Place, HashSet<String>> = HashMap::new();
    for link in links {
        if books.iter().any(|book| book.id == link.book) {
            continue;
        }
        let mut at = None;
        if let Some(series) = &link.series {
            if !known.contains_key(series) {
                known.insert(series, written.within(&link.author, series)?);
            }
            let within = known.get(series);
            let numbered = books.iter().map(|book| {
                let beside = placed.get(&book.id).map_or_else(
                    || within.is_some_and(|within| within.contains(&book.id)),
                    |place| *place == series,
                );
                (beside.then_some(series.1.as_str()), book.number)
            });
            at = slot(numbered, Some(&series.1), link.number);
            placed.insert(link.book.clone(), series);
        }
        let book = Placed {
            id: link.book.clone(),
            number: link.number,
        };
        books.insert(at.unwrap_or(books.len()), book);
    }
    Ok(())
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
