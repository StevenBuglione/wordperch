use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::spaces::KeyFilter;
use wordperch_intelligence_api::rules::unread::{Thoughts, Unread};
use wordperch_library_api::notes::Notes as _;
use wordperch_store::{Result, Store};

type Load = fn(&Connection, &str, &str, &[String]) -> Result<Unread>;

#[derive(Default)]
struct State {
    keys: KeyFilter,
    thoughts: Thoughts,
    unread: Option<Unread>,
}

pub(crate) struct Guard {
    store: Arc<Store>,
    reader: String,
    book: Option<String>,
    said: Vec<String>,
    load: Load,
    state: Mutex<State>,
    why: OnceLock<&'static str>,
}

fn load<C: crate::Config>(db: &Connection, reader: &str, book: &str, said: &[String]) -> Result<Unread> {
    let Some(edition) = C::Notes::edition_for(db, reader, book)? else {
        return Ok(Unread::unknown());
    };
    let scope = crate::assistant::read_scope::<C>(db, reader, &edition, book)?;
    let sections: Vec<(String, String)> = db
        .prepare("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([&edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if sections.is_empty() {
        return Ok(Unread::unknown());
    }
    let read: Vec<String> = scope.passages.iter().map(|p| utf16::from_units(&p.text)).collect();
    let place = scope.passages.last();
    let ahead: Vec<String> = match place.and_then(|p| sections.iter().position(|(href, _)| *href == p.href)) {
        Some(at) => {
            let end = place.and_then(|p| usize::try_from(p.end).ok()).unwrap_or(0);
            let units = |text: &str| text.encode_utf16().skip(end).collect::<Vec<u16>>();
            let rest = sections.get(at).map(|(_, text)| utf16::from_units(&units(text)));
            let later = sections.iter().skip(at + 1).map(|(_, text)| text.clone());
            rest.into_iter().chain(later).collect()
        }
        None => sections.into_iter().map(|(_, text)| text).collect(),
    };
    let read: Vec<&str> = read.iter().map(String::as_str).collect();
    let ahead: Vec<&str> = ahead.iter().map(String::as_str).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    Ok(Unread::new(&read, &ahead, &said, scope.up_to))
}

impl Guard {
    pub(crate) fn new<C: crate::Config>(
        store: &Arc<Store>,
        reader: &str,
        book: Option<&str>,
        said: Vec<String>,
    ) -> Self {
        Self {
            store: Arc::clone(store),
            reader: reader.to_owned(),
            book: book.map(str::to_owned),
            said,
            load: load::<C>,
            state: Mutex::default(),
            why: OnceLock::new(),
        }
    }

    pub(crate) fn push(&self, piece: &str) -> String {
        self.with(|state, unread| {
            let clean = state.keys.push(piece);
            state.thoughts.push(&clean, unread)
        })
    }

    pub(crate) fn pause(&self) -> String {
        self.with(|state, unread| {
            let rest = state.keys.finish();
            let said = state.thoughts.push(&rest, unread);
            said + &state.thoughts.pause(unread)
        })
    }

    pub(crate) fn held_back(&self) -> Option<&'static str> {
        self.why.get().copied()
    }

    fn with(&self, change: impl FnOnce(&mut State, &Unread) -> String) -> String {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.thoughts.over() {
            return String::new();
        }
        let unread = state.unread.take().unwrap_or_else(|| self.unread());
        let said = change(&mut state, &unread);
        state.unread = Some(unread);
        let over = state.thoughts.over();
        drop(state);
        let private = !said.is_empty() && self.private();
        if private {
            self.why.get_or_init(|| "private_book");
        } else if over {
            self.why
                .get_or_init(|| if self.book.is_some() { "unread" } else { "no_book" });
        }
        if private { String::new() } else { said }
    }

    fn unread(&self) -> Unread {
        let Some(book) = self.book.as_deref() else {
            return Unread::unknown();
        };
        let loaded = self.store.read(|db| (self.load)(db, &self.reader, book, &self.said));
        loaded.unwrap_or_else(|_| Unread::unknown())
    }

    fn private(&self) -> bool {
        let book = self.book.as_deref();
        let told = self.store.read(|db| super::privacy(db, &self.reader, book));
        told.map_or(true, |(_, private)| private)
    }
}
