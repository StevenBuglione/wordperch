use std::collections::HashMap;

use serde_json::json;
use wordperch_core::utf16;
use wordperch_notebook_api::OpenQuestion;

use super::super::answer::{Ask, Kind, Note, Reply, number};
use super::super::draft::{Target, Words, linked};
use super::super::quotes::Found;
use super::super::{ANSWERS, FROM, WORDPERCH, said};
use super::{
    Asked, FACT, Fit, IDEA, Judge, Judged, MOST_SOURCES, NAMED_PAGE, QUESTION, QUOTE, Settled, UNREADABLE, new_id,
};
use crate::model::clip;
use wordperch_contract::types::NoteSource;

impl Judge<'_> {
    fn their_question(&self, scrap: usize) -> Option<String> {
        let scrap = self.packet.scraps.get(scrap)?;
        let text = said::line(&scrap.text);
        let asked = scrap.kind == "question" || said::asks_something(&text);
        (asked && !text.is_empty()).then_some(text)
    }

    fn questions_of(&self, note: &Note) -> Vec<(usize, String)> {
        let mut found: Vec<(usize, String)> = Vec::new();
        for at in note.scraps.iter().filter_map(|name| number(name, 's')) {
            if let Some(question) = self.their_question(at)
                && found.iter().all(|(held, _)| *held != at)
            {
                found.push((at, question));
            }
        }
        found
    }

    pub(super) fn wondered(&self, note: &Note) -> Judged<Option<(usize, String)>> {
        let questions = self.questions_of(note);
        let alike = |question: &str| said::shared_words(question, &note.text);
        let Some(most) = questions.iter().map(|(_, question)| alike(question)).max() else {
            return Ok(None);
        };
        let mut closest = questions.into_iter().filter(|(_, question)| alike(question) == most);
        match (closest.next(), closest.next()) {
            (Some(only), None) => Ok(Some(only)),
            _ => Err(QUESTION),
        }
    }

    pub(super) fn named_in(&self, text: &str) -> Vec<Target> {
        let every: Vec<&Target> = self.everyone.iter().collect();
        let (_, unsaid) = linked(text, &every);
        let said = self.everyone.iter().filter(|target| !unsaid.contains(target));
        said.cloned().collect()
    }

    pub(super) fn settled(&mut self, settled: Settled) -> Judged<()> {
        let Some(question) = self.their_question(settled.scrap) else {
            return Ok(());
        };
        let named = self.named_in(&question);
        let target = if let [only] = named.as_slice() {
            only.clone()
        } else {
            let made = Target::new(new_id()?, clip(&question, NAMED_PAGE));
            self.steps.make(&made, Kind::Question.name(), &self.packet.book);
            self.made += 1;
            made
        };
        self.open(&target.page);
        let words = self.their_words(settled.scrap, question, Some(settled));
        self.write(&target, words, &named, None, None).map(drop)
    }

    pub(super) fn their_words(&self, scrap: usize, question: String, settled: Option<Settled>) -> Words {
        let mut words = Words::new("prompt", question);
        words.sources = self
            .packet
            .scraps
            .get(scrap)
            .map(|scrap| self.source(scrap))
            .into_iter()
            .collect();
        if let Some(settled) = settled {
            words.fields.insert("answer".to_owned(), json!(settled.answer));
            words.sources.push(self.passage(&settled.found));
        }
        words
    }

    pub(super) fn retold(&self, note: &Note, text: &str) -> Option<(usize, String, String)> {
        let open = |(at, _): &(usize, String)| {
            !self.wondered.contains(at) && self.waiting.iter().all(|settled| settled.scrap != *at)
        };
        let mut questions = self.questions_of(note).into_iter().filter(open);
        let (Some((scrap, question)), None) = (questions.next(), questions.next()) else {
            return None;
        };
        Some((scrap, question, said::without_a_retold_question(text)?))
    }

    pub(super) fn asked(&mut self, note: &Note, fit: Fit, target: &Target) -> Judged<()> {
        let links = self.links(note, &fit.text);
        self.open(&target.page);
        let mut words = if let Some(scrap) = fit.wondered {
            let answered = self.waiting.iter().position(|settled| settled.scrap == scrap);
            let settled = answered.map(|at| self.waiting.remove(at));
            let words = self.their_words(scrap, fit.text, settled);
            let more = fit.sources.into_iter().filter(|source| !words.sources.contains(source));
            let more: Vec<NoteSource> = more.collect();
            let mut words = words;
            words.sources.extend(more);
            words
        } else {
            let mut words = Words::new("prompt", fit.text);
            words.fields.insert(FROM.to_owned(), json!(WORDPERCH));
            words.sources = fit.sources;
            words
        };
        words.sources.truncate(MOST_SOURCES);
        self.write(target, words, &links, None, fit.quote).map(drop)
    }

    fn replied_to(&self, name: &str) -> Option<Asked> {
        if let Some(at) = number(name, 'q') {
            return self.packet.questions.get(at).map(|_| Asked::Before(at));
        }
        let at = number(name, 's')?;
        let scrap = self.packet.scraps.get(at)?;
        let from_it = |question: &OpenQuestion| {
            let mut sources = question.block.sources.iter();
            sources.any(|source| source.id.as_ref() == Some(&scrap.id))
        };
        let questions = self.packet.questions.iter().enumerate();
        let mut held = questions.filter(|(_, question)| from_it(question)).map(|(at, _)| at);
        match (held.next(), held.next()) {
            (Some(only), None) => Some(Asked::Before(only)),
            (Some(_), Some(_)) => None,
            (None, _) => self.their_question(at).map(|_| Asked::Now(at)),
        }
    }

    pub(super) fn answers(&mut self, replies: &[Reply]) -> Judged<Option<String>> {
        let mut first: HashMap<Asked, String> = HashMap::new();
        for reply in replies {
            let asked = self.replied_to(&reply.question);
            let Some(asked) = asked.filter(|asked| !first.contains_key(asked)) else {
                self.drop(QUESTION);
                continue;
            };
            if !said::one_idea(&reply.answer) {
                self.drop(IDEA);
                continue;
            }
            let Some(found) = self.quote(&reply.quote)? else {
                self.drop(QUOTE);
                continue;
            };
            if !self.facts.numbers_are_known(&reply.answer) {
                self.drop(FACT);
                continue;
            }
            self.answers += 1;
            let answer = said::line(&reply.answer);
            first.insert(asked, self.reply(asked, answer, found)?);
        }
        Ok(first
            .into_iter()
            .min_by_key(|(asked, _)| *asked)
            .map(|(_, question)| question))
    }

    fn reply(&mut self, asked: Asked, answer: String, found: Found) -> Judged<String> {
        match asked {
            Asked::Before(at) => {
                let question = self.packet.questions.get(at).ok_or(QUESTION)?;
                self.answered(question, answer, &found)?;
                Ok(question.block.text.clone())
            }
            Asked::Now(scrap) => {
                self.waiting.push(Settled { scrap, answer, found });
                Ok(self.their_question(scrap).unwrap_or_default())
            }
        }
    }

    fn answered(&mut self, question: &OpenQuestion, text: String, found: &Found) -> Judged<()> {
        self.steps.open(&question.page, question.revision);
        if self.first.is_none() {
            self.first = Some(question.page.clone());
        }
        let (block, source) = (&question.block, self.passage(found));
        if block.by_reader {
            let mut words = Words::new("paragraph", text);
            words.fields.insert(ANSWERS.to_owned(), json!(block.id));
            words.sources = vec![source];
            self.steps.add(&question.page, &new_id()?, words, Some(&block.id));
            return Ok(());
        }
        let mut words = Words::new("prompt", block.text.clone());
        words.fields.clone_from(&block.fields);
        words.fields.insert("answer".to_owned(), json!(text));
        words.sources.clone_from(&block.sources);
        words.sources.truncate(MOST_SOURCES - 1);
        words.sources.push(source);
        self.steps.change(&question.page, &block.id, words);
        Ok(())
    }

    pub(super) fn ask(&mut self, ask: &Ask) -> Judged<bool> {
        if utf16::is_blank(&ask.text) {
            return Ok(false);
        }
        if !self.packet.may_ask {
            return Err(UNREADABLE);
        }
        let text = said::line(&ask.text);
        let fault = if !said::short_question(&text) {
            Some(IDEA)
        } else if !self.facts.a_question_is_true(&text) {
            Some(FACT)
        } else {
            None
        };
        let target = match (fault, self.target(&ask.page)) {
            (Some(code), _) | (None, Err(code)) => {
                self.drop(code);
                return Ok(false);
            }
            (None, Ok(target)) => target,
        };
        self.open(&target.page);
        let mut words = Words::new("prompt", text);
        words.fields.insert(FROM.to_owned(), json!(WORDPERCH));
        self.steps.add(&target.page, &new_id()?, words, None);
        Ok(true)
    }
}
