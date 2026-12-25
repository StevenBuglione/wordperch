use std::cell::{Cell, RefCell};

use super::places::{Place, can_follow, cuts_a_word};
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(clippy::mem_forget, reason = "wit-bindgen generates this code")]
pub mod bindings {
    wit_bindgen::generate!({
        world: "speech-times-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::speech_times::bindings",
        additional_derives: [PartialEq, Eq],
    });
}

use bindings::exports::wordperch::plugin::speech_times as exports;
pub use exports::Word;

const MOST_SKIPPED: usize = 3;

thread_local! {
    static TOLD: Cell<bool> = const { Cell::new(false) };
    static WORDS: RefCell<Vec<Word>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn begins(told: bool) {
    TOLD.set(told);
    WORDS.take();
}

pub(super) fn hears(words: Vec<Word>) {
    WORDS.with_borrow_mut(|known| known.extend(words));
}

impl<T: Exports> exports::Guest for T {
    fn told() -> bool {
        TOLD.get()
    }

    fn words() -> Vec<Word> {
        WORDS.take()
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}

#[derive(Clone, Debug)]
pub struct WordPlaces {
    text: Vec<char>,
    after: usize,
    last: Option<Place>,
}

fn is_same(one: &[char], other: &[char]) -> bool {
    one.len() == other.len()
        && one
            .iter()
            .zip(other)
            .all(|(one, other)| one.to_lowercase().eq(other.to_lowercase()))
}

impl WordPlaces {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.chars().collect(),
            after: 0,
            last: None,
        }
    }

    pub fn find(&mut self, word: &str) -> Option<(u32, u32)> {
        let word: Vec<char> = word
            .trim_matches(|letter: char| !letter.is_alphanumeric())
            .chars()
            .collect();
        if word.is_empty() {
            return None;
        }
        let mut skipped = 0;
        for start in self.after..self.text.len() {
            let begins = self.text.get(start).is_some_and(|letter| letter.is_alphanumeric());
            if !begins || cuts_a_word(&self.text, start) {
                continue;
            }
            let end = start + word.len();
            let here = self.text.get(start..end).is_some_and(|here| is_same(here, &word));
            if here && !cuts_a_word(&self.text, end) {
                self.after = end;
                return Some((u32::try_from(start).ok()?, u32::try_from(end).ok()?));
            }
            skipped += 1;
            if skipped > MOST_SKIPPED {
                return None;
            }
        }
        None
    }

    pub fn word(&mut self, word: &str, from_ms: u32, to_ms: u32) -> Option<Word> {
        let (start, end) = self.find(word)?;
        let place = Place {
            start,
            end,
            from_ms,
            to_ms,
        };
        can_follow(&self.text, self.last, place).then(|| {
            self.last = Some(place);
            Word {
                start,
                end,
                from_ms,
                to_ms,
            }
        })
    }
}
