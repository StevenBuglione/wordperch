use crate::notes::Note;
use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub revision: i32,
    pub streak: i32,
    pub due_at: i64,
    pub due: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Grade {
    pub review_id: String,
    pub revision: i32,
    pub recalled: bool,
    pub operation_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub book_title: String,
    pub chapter: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub kind: &'static str,
    pub quote: Option<String>,
    pub book_id: Option<String>,
    pub href: Option<String>,
    pub revision: Option<i32>,
    pub review: Option<Review>,
    pub placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

pub const UNTITLED: &str = "Study note";
pub const UNKNOWN_BOOK: &str = "Saved study note";
pub const UNTITLED_IMPORT: &str = "Note";
pub const IMPORTED: &str = "Vault note";

fn say(kept: &mut String, language: Language) {
    let said = match (language, kept.as_str()) {
        (Language::Spanish, UNTITLED) => "Nota de estudio",
        (Language::Spanish, UNKNOWN_BOOK) => "Nota de estudio guardada",
        (Language::Spanish, UNTITLED_IMPORT) => "Nota",
        (Language::Spanish, IMPORTED) => "Nota importada",
        _ => return,
    };
    said.clone_into(kept);
}

impl Entry {
    pub fn study(
        id: String,
        title: String,
        book_title: String,
        chapter: String,
        body: String,
        created_at: i64,
    ) -> Self {
        Self {
            id,
            title,
            book_title,
            chapter,
            chapter_title: None,
            body,
            created_at,
            kind: "study",
            quote: None,
            book_id: None,
            href: None,
            revision: None,
            review: None,
            placement: None,
            author: None,
        }
    }

    #[must_use]
    pub fn said_in(mut self, language: Language) -> Self {
        if self.kind == "study" {
            say(&mut self.title, language);
            say(&mut self.book_title, language);
        }
        self
    }

    pub fn own(n: Note, book_title: String, review: Option<Review>) -> Self {
        let chapter = n.chapter.map(|c| format!("Chapter {c}"));
        Self {
            title: chapter.clone().unwrap_or_else(|| "Highlight".into()),
            chapter: chapter.unwrap_or_else(|| n.href.clone()),
            chapter_title: None,
            book_title,
            created_at: n.updated_at,
            kind: if utf16::is_blank(&n.body) { "highlight" } else { "note" },
            href: n.placement.is_none().then(|| format!("{}#{}", n.href, n.start)),
            revision: Some(n.revision),
            review,
            placement: n.placement,
            author: n.author,
            quote: Some(n.quote),
            book_id: Some(n.book_id),
            body: n.body,
            id: n.id,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub notes: Vec<Entry>,
    pub more: bool,
    pub forms: serde_json::Value,
}

pub type Card = (String, String, Option<i32>, String, String, i32, i64);
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteText {
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
    pub edition: String,
    pub href: String,
    pub start: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span<'a> {
    pub limit: i64,
    pub before: i64,
    pub after: &'a str,
}

pub type Within<'a> = Option<&'a [String]>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    pub book: String,
    pub edition: String,
}

pub trait Notebook<D: Db> {
    fn notes_in_order(db: &D::Conn, principal: &str, book: &str) -> Result<Vec<NoteText>, D::Failure>;
    fn note_counts(db: &D::Conn, principal: &str, book: &str) -> Result<Vec<(String, i32)>, D::Failure>;
    fn recent_notes(db: &D::Conn, principal: &str, limit: i32) -> Result<Vec<Note>, D::Failure>;
    fn cards(db: &D::Conn, principal: &str, due: bool, limit: i32, now: i64) -> Result<Vec<Card>, D::Failure>;
    fn cards_due(db: &D::Conn, principal: &str, now: i64, within: Within<'_>) -> Result<i64, D::Failure>;
    fn notes_due(db: &D::Conn, principal: &str, book: &str, now: i64) -> Result<Vec<String>, D::Failure>;
    fn book_of_review(db: &D::Conn, principal: &str, review: &str) -> Result<Option<String>, D::Failure>;
    fn grade(db: &D::Conn, principal: &str, input: &Grade, now: i64) -> Result<Review, D::Failure>;
    fn forms() -> serde_json::Value;
    fn entries(
        db: &D::Conn,
        principal: &str,
        span: Span<'_>,
        now: i64,
        within: Within<'_>,
    ) -> Result<Vec<Entry>, D::Failure>;
    fn brief(db: &D::Conn, principal: &str, limit: i64, within: Within<'_>) -> Result<Vec<Entry>, D::Failure>;
    fn noted(db: &D::Conn, principal: &str) -> Result<Vec<Noted>, D::Failure>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_words_the_server_gave_a_note_change_with_the_language() {
        let note = |title: &str, book: &str| {
            Entry::study(
                "id".into(),
                title.into(),
                book.into(),
                "text/one.xhtml".into(),
                String::new(),
                1,
            )
        };
        let said = note(UNTITLED, UNKNOWN_BOOK).said_in(Language::Spanish);
        assert_eq!(
            (said.title.as_str(), said.book_title.as_str()),
            ("Nota de estudio", "Nota de estudio guardada")
        );
        let said = note(UNTITLED_IMPORT, IMPORTED).said_in(Language::Spanish);
        assert_eq!(
            (said.title.as_str(), said.book_title.as_str()),
            ("Nota", "Nota importada")
        );
        let own = note("The oiled gate", "The Harbour Wall").said_in(Language::Spanish);
        assert_eq!(
            (own.title.as_str(), own.book_title.as_str()),
            ("The oiled gate", "The Harbour Wall")
        );
        let english = note(UNTITLED, UNKNOWN_BOOK).said_in(Language::English);
        assert_eq!(
            (english.title.as_str(), english.book_title.as_str()),
            (UNTITLED, UNKNOWN_BOOK)
        );
    }
}
