use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use wordperch_core::utf16;
use wordperch_notebook_api::{Choice, Passage, Passed, Settled, Wondered, Wonders};

use super::{AHEAD, Answer, FACT, IDEA, Judge, Judged, QUESTION, QUOTE, UNREADABLE, same};
use crate::tidy::answer::number;
use crate::tidy::quotes::{self, Found};
use crate::tidy::said;

const LONGEST_QUESTION: usize = 200;
const LONGEST_CHOICE: usize = 80;
const LONGEST_THOUGHT: usize = 120;
const LONGEST_ANSWER: usize = 240;
const TWICE: &str = "tidy_choices_alike";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    text: String,
    choices: Vec<GivenChoice>,
    quote: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenChoice {
    text: String,
    after: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenAnswer {
    question: String,
    text: String,
    quote: String,
}

fn passed(found: Found) -> Passed {
    Passed {
        href: found.href,
        start: found.start,
        end: found.end,
    }
}

fn short(text: &str, most: usize) -> Judged<String> {
    let text = said::line(text);
    if text.is_empty() || utf16::utf16_len(&text) > most {
        Err(IDEA)
    } else {
        Ok(text)
    }
}

impl Judge<'_> {
    pub(super) fn wonders(&self, answer: &Answer) -> (Wonders, Vec<&'static str>) {
        let mut dropped = Vec::new();
        let asked = match answer.chapter_question.as_ref().map(|given| self.wondering(given)) {
            Some(Ok(asked)) => asked,
            Some(Err(code)) => {
                dropped.push(code);
                None
            }
            None => None,
        };
        let (mut settled, mut known) = (Vec::new(), HashSet::new());
        for given in answer.settled.as_ref().and_then(Value::as_array).into_iter().flatten() {
            match self.since(given) {
                Ok(one) if known.insert(one.question.clone()) => settled.push(one),
                Ok(_) => dropped.push(QUESTION),
                Err(code) => dropped.push(code),
            }
        }
        (Wonders { asked, settled }, dropped)
    }

    fn true_so_far(&self, text: &str) -> Judged<()> {
        if self.ahead.told(text) {
            return Err(AHEAD);
        }
        if said::quoted(text).any(|quote| !self.said.contains(&quotes::plain(quote))) {
            return Err(QUOTE);
        }
        Ok(())
    }

    fn told_so_far(&self, text: &str) -> Judged<()> {
        self.true_so_far(text)?;
        if self.facts.numbers_are_known(text) {
            Ok(())
        } else {
            Err(FACT)
        }
    }

    fn said_in(&self, quote: &str, within: impl Fn(i64) -> bool) -> Judged<Found> {
        let read = self.packet.reading.read.iter();
        let read: Vec<Passage> = read
            .filter(|passage| passage.chapter.is_some_and(&within))
            .cloned()
            .collect();
        quotes::find(&read, quote).ok_or(QUOTE)
    }

    fn wondering(&self, given: &Value) -> Judged<Option<Wondered>> {
        let Some(chapter) = self.packet.wonder.chapter else {
            return Ok(None);
        };
        let given = Given::deserialize(given).map_err(|_| UNREADABLE)?;
        if utf16::is_blank(&given.text) {
            return Ok(None);
        }
        let text = short(&given.text, LONGEST_QUESTION)?;
        if !said::question(&text) {
            return Err(IDEA);
        }
        self.true_so_far(&text)?;
        if !self.facts.a_question_is_true(&text) {
            return Err(FACT);
        }
        let choices = given.choices.iter().map(|choice| self.choice(choice));
        let choices: [Choice; 2] = choices
            .collect::<Judged<Vec<_>>>()?
            .try_into()
            .map_err(|_| UNREADABLE)?;
        let [first, second] = &choices;
        if same(&first.text, &second.text) || same(&first.thought, &second.thought) {
            return Err(TWICE);
        }
        let found = self.said_in(&given.quote, |said| said == chapter)?;
        Ok(Some(Wondered {
            chapter,
            text,
            choices,
            source: passed(found),
        }))
    }

    fn choice(&self, given: &GivenChoice) -> Judged<Choice> {
        let text = short(&given.text, LONGEST_CHOICE)?;
        let thought = short(given.after.trim_end_matches(['.', ' ']), LONGEST_THOUGHT)?;
        self.told_so_far(&text)?;
        self.told_so_far(&thought)?;
        Ok(Choice { text, thought })
    }

    fn since(&self, given: &Value) -> Judged<Settled> {
        let given = GivenAnswer::deserialize(given).map_err(|_| UNREADABLE)?;
        let at = number(&given.question, 'w').ok_or(QUESTION)?;
        let asked = self.packet.wonder.unsettled.get(at).ok_or(QUESTION)?;
        let text = short(&given.text, LONGEST_ANSWER)?;
        if !said::one_idea(&text) {
            return Err(IDEA);
        }
        self.told_so_far(&text)?;
        let found = self.said_in(&given.quote, |said| said > asked.chapter)?;
        Ok(Settled {
            question: asked.id.clone(),
            text,
            source: passed(found),
        })
    }
}
