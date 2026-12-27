use crate::catalog::query::{Shown, View};
use std::ops::Deref;
use wordperch_core::db::Db;
use wordperch_core::reading::kavita::KavitaProgress;
use wordperch_library_provider_api::AgeLimit;

#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub upstream_series: String,
    pub number: Option<f64>,
    pub position: i64,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub word_count: i64,
    pub series_books: i64,
    pub library_id: String,
    pub writers: Vec<(String, String)>,
    pub age_rating: i64,
    pub connection: String,
    pub shown_in: Option<String>,
    pub settled: bool,
    pub credited: Vec<(String, String)>,
}

impl Book {
    pub fn author(&self) -> Option<&str> {
        self.writers.first().map(|(_, name)| name.as_str())
    }

    pub fn writer_ids(&self) -> Vec<String> {
        self.writers
            .iter()
            .map(|(id, _)| {
                let known = self.credited.iter().find(|(own, _)| own == id);
                known.map_or(id, |(_, author)| author).clone()
            })
            .collect()
    }

    pub fn allowed(&self, libraries: &[String], age: Option<AgeLimit>, shown: &Shown) -> bool {
        libraries.contains(&self.library_id)
            && age.is_none_or(|age| age.allows(self.age_rating))
            && shown.shows(&self.connection, &self.upstream_series)
    }
}

#[derive(Debug, Default)]
pub struct Every {
    books: Vec<Book>,
    by_id: Vec<usize>,
    by_series: Vec<usize>,
}

impl Every {
    pub fn new(books: Vec<Book>) -> Self {
        let sorted = |key: fn(&Book) -> &str| {
            let mut places: Vec<usize> = (0..books.len()).collect();
            places.sort_by_key(|at| books.get(*at).map(key));
            places
        };
        Self {
            by_id: sorted(|book| &book.id),
            by_series: sorted(|book| &book.upstream_series),
            books,
        }
    }

    fn found<'a>(
        &'a self,
        places: &'a [usize],
        key: fn(&Book) -> &str,
        wanted: &'a str,
    ) -> impl DoubleEndedIterator<Item = &'a Book> {
        let of = move |at: &usize| self.books.get(*at).map(key);
        let from = places.partition_point(|at| of(at) < Some(wanted));
        let rest = places.get(from..).unwrap_or_default();
        let many = rest.partition_point(|at| of(at) == Some(wanted));
        rest.iter().take(many).filter_map(|at| self.books.get(*at))
    }

    pub fn copies<'a>(&'a self, id: &'a str) -> impl DoubleEndedIterator<Item = &'a Book> {
        self.found(&self.by_id, |book| &book.id, id)
    }

    pub fn of_series<'a>(&'a self, series: &'a str) -> impl DoubleEndedIterator<Item = &'a Book> {
        self.found(&self.by_series, |book| &book.upstream_series, series)
    }
}

impl Deref for Every {
    type Target = [Book];

    fn deref(&self) -> &[Book] {
        &self.books
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub id: String,
    pub library_id: String,
    pub name: String,
}

pub trait Books<D: Db> {
    fn every_book(db: &D::Conn) -> Result<Vec<Book>, D::Error>;
    fn newest_series(
        db: &D::Conn,
        view: &View,
        limit: i64,
        only: Option<&[String]>,
    ) -> Result<Vec<(Series, Option<String>)>, D::Error>;
    fn kavita_progress(
        db: &D::Conn,
        principal: &str,
        connection: &str,
    ) -> Result<Vec<(String, KavitaProgress)>, D::Error>;
    fn in_progress(db: &D::Conn, principal: &str, connection: &str) -> Result<Vec<String>, D::Error>;
}

#[cfg(test)]
mod tests {
    use super::{Book, Every};

    #[test]
    fn books_are_found_by_id_and_by_series_in_the_order_they_were_listed() {
        let listed = [
            ("maple", "2", "a"),
            ("birch", "1", "b"),
            ("maple", "1", "c"),
            ("cedar", "2", "d"),
        ];
        let every = Every::new(
            listed
                .map(|(id, series, title)| Book {
                    id: id.into(),
                    title: title.into(),
                    upstream_series: series.into(),
                    number: None,
                    position: 0,
                    genres: Vec::new(),
                    tags: Vec::new(),
                    word_count: 0,
                    series_books: 0,
                    library_id: String::new(),
                    writers: Vec::new(),
                    age_rating: 0,
                    connection: String::new(),
                    shown_in: None,
                    credited: Vec::new(),
                    settled: false,
                })
                .into(),
        );
        let copies = |id: &str| every.copies(id).map(|book| book.title.clone()).collect::<String>();
        let series = |id: &str| every.of_series(id).map(|book| book.title.clone()).collect::<String>();
        assert_eq!(["birch", "cedar", "maple"].map(copies), ["b", "d", "ac"]);
        assert_eq!(["1", "2"].map(series), ["bc", "ad"]);
        assert_eq!(["", "beech", "zelkova"].map(copies), ["", "", ""]);
        assert_eq!(every.len(), 4);
        assert_eq!(Every::default().copies("maple").count(), 0);
    }
}
