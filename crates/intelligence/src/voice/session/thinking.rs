use std::sync::Arc;

use wordperch_harness_api::Thinking as Form;
use wordperch_store::Store;

use super::Talk;
use crate::gate::Guard;

const MOST_SAID: usize = 24;

type Begin = fn(&Arc<Store>, &str, Option<&str>, Vec<String>) -> Guard;

pub(super) struct Thinking<'a> {
    talk: &'a Talk,
    form: Form,
    said: Vec<String>,
    begin: Begin,
    guard: Option<Guard>,
}

impl<'a> Thinking<'a> {
    pub(super) fn new<C: crate::Config>(talk: &'a Talk) -> Self {
        let about = [talk.title.clone(), talk.passage.clone()];
        let earlier = talk.earlier.iter().map(|message| message.text.clone());
        Self {
            talk,
            form: talk.agent.abilities().thinking,
            said: about.into_iter().chain(earlier).collect(),
            begin: Guard::new::<C>,
            guard: None,
        }
    }

    pub(super) fn said(&mut self, words: &str) {
        self.said.push(words.to_owned());
        if self.said.len() > MOST_SAID {
            self.said.remove(0);
        }
    }

    pub(super) fn begins(&mut self) {
        self.guard = None;
    }

    pub(super) const fn summary(&self) -> bool {
        self.form.is_summary()
    }

    pub(super) fn held_back(&self) -> Option<&'static str> {
        self.guard.as_ref()?.held_back()
    }

    pub(super) fn heard(&mut self, text: &str, last: bool) -> String {
        if !self.form.has_words() {
            return String::new();
        }
        let guard = self.guard.get_or_insert_with(|| {
            let (reader, book) = (&self.talk.reader, self.talk.book.as_deref());
            (self.begin)(self.talk.tasks.store(), reader, book, self.said.clone())
                .answered_by(self.talk.model.as_deref())
        });
        let said = guard.push(text);
        if last { said + &guard.pause() } else { said }
    }
}
