use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ahead::Met;
use wordperch_intelligence_api::rules::spaces::KeyFilter;
use wordperch_intelligence_api::rules::unread::{Thoughts, Unread};
use wordperch_library_api::catalog::Catalog as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_store::{Result, Store};

use super::Kept;
use crate::tasks::store::Tasks;

const CONVERSING: [&str; 18] = [
    "WordPerch",
    "Anthropic",
    "Claude",
    "Opus",
    "Sonnet",
    "Haiku",
    "Fable",
    "OpenAI",
    "ChatGPT",
    "GPT",
    "Codex",
    "Google",
    "Antigravity",
    "Gemini",
    "OpenRouter",
    "DeepSeek",
    "Mistral",
    "Qwen",
];

type Load = fn(&Connection, &Arc<Kept>, &str, &str, (&[String], Option<&str>)) -> Result<Unread>;

#[derive(Default)]
struct State {
    keys: KeyFilter,
    thoughts: Thoughts,
    unread: Option<Unread>,
}

pub(crate) struct Guard {
    store: Arc<Store>,
    kept: Arc<Kept>,
    reader: String,
    book: Option<String>,
    said: Vec<String>,
    model: Option<String>,
    load: Load,
    state: Mutex<State>,
    why: OnceLock<&'static str>,
}

fn load<C: crate::Config>(
    db: &Connection,
    kept: &Arc<Kept>,
    reader: &str,
    book: &str,
    (said, model): (&[String], Option<&str>),
) -> Result<Unread> {
    let Some(edition) = C::Notes::edition_for(db, reader, book)? else {
        return Ok(Unread::unknown());
    };
    let scope = crate::assistant::read_scope::<C>(db, reader, &edition, book)?;
    let (sections, place) = crate::voice::whole::<C>(db, reader, &edition)?;
    let place = place.as_ref().map(|(href, offset)| (href.as_str(), *offset));
    let ahead = kept.ahead(&sections, place, || crate::voice::later(&sections, place));
    let read: Vec<String> = scope.passages.iter().map(|p| utf16::from_units(&p.text)).collect();
    let read: Vec<&str> = read.iter().map(String::as_str).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let writers = C::Catalog::writers(db, book)?;
    let writers = writers.iter().map(String::as_str);
    let conversing: Vec<&str> = writers.chain(CONVERSING).chain(model).collect();
    let met = Met::new(&read, &said, scope.up_to).setting_aside(&conversing);
    Ok(Unread::of(ahead, met))
}

impl Guard {
    pub(crate) fn new<C: crate::Config>(tasks: &Tasks, reader: &str, book: Option<&str>, said: Vec<String>) -> Self {
        Self {
            store: Arc::clone(tasks.store()),
            kept: Arc::clone(tasks.unread()),
            reader: reader.to_owned(),
            book: book.map(str::to_owned),
            said,
            model: None,
            load: load::<C>,
            state: Mutex::default(),
            why: OnceLock::new(),
        }
    }

    pub(crate) fn answered_by(self, model: Option<&str>) -> Self {
        Self {
            model: model.map(str::to_owned),
            ..self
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
        let loaded = self
            .store
            .read(|db| (self.load)(db, &self.kept, &self.reader, book, (&self.said, self.model.as_deref())));
        loaded.unwrap_or_else(|_| Unread::unknown())
    }

    fn private(&self) -> bool {
        let book = self.book.as_deref();
        let told = self.store.read(|db| super::privacy(db, &self.reader, book));
        told.map_or(true, |(_, private)| private)
    }
}
