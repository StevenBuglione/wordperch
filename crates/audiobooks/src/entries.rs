use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::hex;
use wordperch_content::naming::person_id;
use wordperch_core::java::instant;
use wordperch_folders_api::Shelved;
use wordperch_library_provider_api::{BookListing, Person, RECORDED};
use wordperch_store::{CachedReads as _, Error, Result};

struct Known {
    id: String,
    library: String,
    title: String,
    authors: String,
    series: Option<String>,
    series_number: Option<f64>,
    language: Option<String>,
    about: Option<String>,
    year: Option<i64>,
    isbn: Option<String>,
    added_at: i64,
    cover: Option<String>,
}

impl Known {
    fn revision(&self) -> String {
        let mut hash = Sha256::new();
        let (year, isbn) = (self.year.map(|year| year.to_string()), self.isbn.as_deref());
        let told = [&self.series, &self.language, &self.about, &self.cover, &year].map(Option::as_deref);
        for text in [Some(self.title.as_str()), Some(&self.authors), isbn]
            .into_iter()
            .chain(told)
        {
            hash.update([u8::from(text.is_some())]);
            hash.update(text.unwrap_or_default());
            hash.update([0]);
        }
        if let Some(number) = self.series_number {
            hash.update(number.to_be_bytes());
        }
        hex(&hash.finalize())
    }

    fn shelved(self) -> Shelved {
        let authors: Vec<String> = serde_json::from_str(&self.authors).unwrap_or_default();
        Shelved {
            revision: self.revision(),
            section: self.library,
            series: self.series,
            added_at: self.added_at,
            listing: BookListing {
                id: self.id,
                title: Some(self.title.clone()),
                title_name: Some(self.title),
                number: self.series_number,
                volume_name: None,
                range: None,
                special: false,
                pages: 0,
                pages_read: 0,
                last_read_at: None,
                summary: self.about,
                writers: authors
                    .into_iter()
                    .map(|name| Person {
                        id: person_id(&name),
                        name: Some(name),
                    })
                    .collect(),
                genres: vec![],
                age_rating: 0,
                release_date: self.year.map(|year| format!("{year:04}")),
                language: self.language,
                isbn: self.isbn,
                word_count: 0,
                formats: vec![RECORDED.to_owned()],
                created_at: Some(instant(self.added_at)),
                tags: vec![],
            },
        }
    }
}

pub(crate) fn is_one(db: &Connection, id: &str) -> rusqlite::Result<bool> {
    db.query_row_cached("SELECT EXISTS(SELECT 1 FROM audiobook WHERE id=?)", [id], |row| {
        row.get(0)
    })
}

pub(crate) fn shelved(db: &Connection, libraries: &[String]) -> Result<Vec<Shelved>> {
    let libraries = serde_json::to_string(libraries).map_err(|_| Error::Failure("invalid_audiobook"))?;
    let mut query = db.prepare_cached(
        "SELECT id,connection_id,title,authors,series,language,about,year,isbn,added_at,cover,series_number FROM audiobook
         WHERE missing_since IS NULL AND connection_id IN (SELECT value FROM json_each(?)) ORDER BY added_at,id",
    )?;
    let found = query.query_map([libraries], |row| {
        Ok(Known {
            id: row.get(0)?,
            library: row.get(1)?,
            title: row.get(2)?,
            authors: row.get(3)?,
            series: row.get(4)?,
            language: row.get(5)?,
            about: row.get(6)?,
            year: row.get(7)?,
            isbn: row.get(8)?,
            added_at: row.get(9)?,
            cover: row.get(10)?,
            series_number: row.get(11)?,
        })
    })?;
    Ok(found
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(Known::shelved)
        .collect())
}
