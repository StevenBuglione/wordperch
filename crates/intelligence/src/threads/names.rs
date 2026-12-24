use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, named_params};
use wordperch_core::thrown::Start;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::titles::{UNTITLED, from_passage, from_question, numbered};
use wordperch_intelligence_api::spaces::Fence;
use wordperch_store::{CachedReads as _, Result};

use super::clean_title;
use crate::assistant::decode_some;
use crate::spaces::heard;
use crate::tasks::model::Context;

const CHOSEN: char = ' ';
const OPENING: i64 = 12;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Among<'a> {
    Every,
    Book(&'a str),
    Beside(&'a str),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Name {
    title: String,
    early: Option<String>,
    from: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct Names(HashMap<String, Name>);

struct Asked {
    id: String,
    text: String,
    quotes: Vec<String>,
}

struct Kept {
    id: String,
    title: String,
    book: Option<String>,
    book_title: Option<String>,
    asked: Vec<Asked>,
}

pub(super) fn chosen_by_reader(title: &str) -> String {
    format!("{title}{CHOSEN}")
}

pub(crate) fn visible(db: &Connection, message: &str, at: Option<&Fence>) -> Result<bool> {
    let Some(at) = at else {
        return Ok(true);
    };
    Ok(db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM ai_place WHERE subject='message' AND subject_id=:message AND edition_id=:edition
            AND (section,utf16_offset)<=(:section,:offset))",
        named_params! {
            ":message": message, ":edition": at.edition, ":section": at.section, ":offset": at.offset,
        },
        |r| r.get(0),
    )?)
}

impl Kept {
    fn given(&self) -> bool {
        let raw = self.title.as_str();
        let written = |text: &str| clean_title(text).is_ok_and(|title| title == raw);
        raw.ends_with(CHOSEN)
            || raw != UNTITLED
                && !self.book_title.as_deref().is_some_and(written)
                && !self.asked.iter().any(|asked| written(&asked.text))
    }

    fn nameless(&self) -> String {
        let about_the_book = self.book_title.as_deref().and_then(|title| clean_title(title).ok());
        if about_the_book.as_deref() == Some(self.title.as_str()) {
            UNTITLED.to_owned()
        } else {
            self.title.clone()
        }
    }

    fn name(&self) -> Name {
        if self.given() {
            return Name {
                title: utf16::trim(&self.title).to_owned(),
                ..Name::default()
            };
        }
        for (at, asked) in self.asked.iter().enumerate() {
            let words = from_question(&asked.text);
            let passage = asked.quotes.iter().find_map(|quote| from_passage(&asked.text, quote));
            if let Some(title) = passage.or_else(|| words.clone()) {
                return Name {
                    title,
                    early: words.filter(|_| at == 0),
                    from: Some(asked.id.clone()),
                };
            }
        }
        Name {
            title: self.nameless(),
            ..Name::default()
        }
    }
}

fn kept(db: &Connection, reader: &str, among: Among<'_>) -> Result<Vec<Kept>> {
    let (every, book, beside) = match among {
        Among::Every => (true, None, None),
        Among::Book(book) => (false, Some(book), None),
        Among::Beside(thread) => (false, None, Some(thread)),
    };
    let mut statement = db.prepare_cached(
        "SELECT t.id, t.title, t.book_id, t.book_title, m.id, substr(m.text,1,600), m.context FROM ai_thread t
            LEFT JOIN ai_message m ON m.thread_id=t.id AND m.role='reader' AND m.seq<=:opening
            WHERE t.principal_id=:reader AND (:every OR t.book_id IS CASE WHEN :beside IS NULL THEN :book
                ELSE (SELECT s.book_id FROM ai_thread s WHERE s.id=:beside) END)
            ORDER BY t.created_at, t.id, m.seq",
    )?;
    let mut rows = statement.query(named_params! {
        ":opening": OPENING, ":reader": reader, ":every": every, ":book": book, ":beside": beside,
    })?;
    let mut found: Vec<Kept> = Vec::new();
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        if found.last().is_none_or(|last| last.id != id) {
            found.push(Kept {
                id,
                title: r.get(1)?,
                book: r.get(2)?,
                book_title: r.get(3)?,
                asked: Vec::new(),
            });
        }
        let (Some(message), Some(last)) = (r.get::<_, Option<String>>(4)?, found.last_mut()) else {
            continue;
        };
        let context: Option<Vec<Context>> = decode_some(r.get::<_, Option<String>>(6)?.as_deref(), Start::Array)?;
        let quotes = context.unwrap_or_default().into_iter().filter_map(|part| part.quote);
        last.asked.push(Asked {
            id: message,
            text: r.get(5)?,
            quotes: quotes.collect(),
        });
    }
    Ok(found)
}

impl Names {
    pub(crate) fn read(db: &Connection, reader: &str, among: Among<'_>) -> Result<Self> {
        let chats: Vec<(Kept, Name)> = kept(db, reader, among)?
            .into_iter()
            .map(|chat| {
                let name = chat.name();
                (chat, name)
            })
            .collect();
        let mut taken: HashSet<(Option<String>, String)> = chats
            .iter()
            .filter(|(_, name)| name.from.is_none())
            .map(|(chat, name)| (chat.book.clone(), name.title.clone()))
            .collect();
        let mut names = HashMap::with_capacity(chats.len());
        for (chat, mut name) in chats {
            if name.from.is_some() {
                let free = (1..=taken.len().saturating_add(1))
                    .map(|count| numbered(&name.title, count))
                    .find(|title| taken.insert((chat.book.clone(), title.clone())));
                name.title = free.unwrap_or(name.title);
            }
            names.insert(chat.id, name);
        }
        Ok(Self(names))
    }

    pub(crate) fn shown(&self, db: &Connection, thread: &str, at: Option<&Fence>) -> Result<Option<String>> {
        let Some(name) = self.0.get(thread) else {
            return Ok(None);
        };
        Ok(match &name.from {
            Some(message) if !visible(db, message, at)? => name.early.clone(),
            Some(_) | None => Some(name.title.clone()),
        })
    }

    pub(crate) fn told(&self, db: &Connection, thread: &str, at: &Fence) -> Result<Option<String>> {
        let from = self.0.get(thread).and_then(|name| name.from.as_deref());
        match from {
            Some(message) if !heard(db, message)? => Ok(None),
            Some(_) | None => self.shown(db, thread, Some(at)),
        }
    }
}
