use crate::catalog::query::View;
use std::collections::HashMap;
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
}

impl Book {
    pub fn author(&self) -> Option<&str> {
        self.writers.first().map(|(_, name)| name.as_str())
    }

    pub fn allowed(&self, libraries: &[String], age: Option<AgeLimit>) -> bool {
        if !libraries.contains(&self.library_id) {
            return false;
        }
        match age.filter(|a| a.rating > 0) {
            None => true,
            Some(age) if self.age_rating <= 0 => age.include_unrated,
            Some(age) => self.age_rating <= i64::from(age.rating),
        }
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
    fn index(books: &[Book]) -> (HashMap<&str, &Book>, HashMap<&str, Vec<&Book>>);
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
