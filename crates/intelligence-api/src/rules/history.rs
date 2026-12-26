use std::collections::HashSet;

use wordperch_core::utf16;

use super::conversation::message_text;
use super::scope::Scope;
use crate::tasks::model::{Message, Role};
use wordperch_providers_api::task::Turn;

pub const ROOM: usize = 64_000;
pub const LONGEST: usize = 12_000;
const OPENING: usize = 2_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub turns: Vec<Turn>,
    pub left_out: usize,
}

fn turn(message: &Message, number: usize, most: usize) -> Turn {
    let whole = message_text(message);
    let length = utf16::utf16_len(&whole);
    let text = if length > most {
        let start = utf16::take(&whole, most);
        format!("{start}\n[Shortened from {length} characters. This is message {number} of the conversation.]")
    } else {
        whole
    };
    let provider = message.provider.as_ref().filter(|_| message.role == Role::Assistant);
    Turn {
        by_reader: message.role == Role::Reader,
        model: provider.map(|p| match &p.model {
            Some(model) if model.contains(&p.label) => model.clone(),
            Some(model) => format!("{model}, {}", p.label),
            None => p.label.clone(),
        }),
        text,
    }
}

pub fn history(messages: &[Message]) -> History {
    let first = messages.iter().position(|m| m.role == Role::Reader);
    let opening = first.and_then(|at| messages.get(at).map(|m| turn(m, at + 1, OPENING)));
    let mut room = ROOM - opening.as_ref().map_or(0, |t| utf16::utf16_len(&t.text));
    let mut turns = Vec::new();
    let mut oldest = messages.len();
    for (at, message) in messages.iter().enumerate().rev() {
        let turn = turn(message, at + 1, LONGEST);
        let Some(left) = room.checked_sub(utf16::utf16_len(&turn.text)) else {
            break;
        };
        room = left;
        oldest = at;
        turns.push(turn);
    }
    let kept = first.filter(|at| *at < oldest).and(opening);
    let left_out = oldest - usize::from(kept.is_some());
    turns.extend(kept);
    turns.reverse();
    History { turns, left_out }
}

pub const RECALLED: usize = 16_000;
const LONGEST_RECALLED: usize = 2_000;

pub fn recalled<S: std::hash::BuildHasher>(messages: &[Message], ahead: Option<&HashSet<String, S>>) -> Vec<Turn> {
    let mut known: Vec<Turn> = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        let answered = message.role == Role::Assistant;
        let within = || ahead.is_none_or(|ahead| message.scope.is_some() && !ahead.contains(&message.id));
        if answered && !within() {
            known.pop_if(|before| before.by_reader);
            continue;
        }
        known.push(turn(message, at + 1, LONGEST_RECALLED));
    }
    let mut room = RECALLED;
    let fits = known.iter().rev().take_while(|turn| {
        let left = room.checked_sub(utf16::utf16_len(&turn.text));
        room = left.unwrap_or(0);
        left.is_some()
    });
    let kept = fits.count();
    known.split_off(known.len() - kept)
}

pub fn about(title: &str, scope: &Scope) -> String {
    let place = match scope.up_to {
        Some(_) if !scope.numbered => "The reader is partway through this book. It has no chapter numbers that \
             WordPerch can read, so never name one. What comes after the passages you are given is still ahead of them, \
             so what happens there is a spoiler."
            .to_owned(),
        Some(0) => "The reader has begun this book and hasn't come to Chapter 1 yet, so what happens in the chapters is \
                    still a spoiler."
            .to_owned(),
        Some(chapter) => format!(
            "The reader has read up to Chapter {chapter}. Later chapters are still ahead of them, so what happens there \
             is a spoiler."
        ),
        None => "The reader hasn't started this book yet, so everything in it is still a spoiler.".to_owned(),
    };
    format!("Title: {title}\n{place}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::model::{Part, TaskProvider};

    fn said(role: Role, text: &str) -> Message {
        Message {
            id: "m".into(),
            thread: "t".into(),
            role,
            parts: vec![Part::Text { text: text.into() }],
            context: Vec::new(),
            task: None,
            provider: (role == Role::Assistant).then(|| TaskProvider {
                id: "claude".into(),
                label: "Claude".into(),
                monogram: "C".into(),
                account: None,
                model: Some("Claude Sonnet 5.5".into()),
                via: None,
                free: false,
                plan: None,
            }),
            sent: None,
            elapsed_ms: None,
            scope: None,
            created_at: 0,
        }
    }

    #[test]
    fn a_short_chat_is_whole_and_names_the_model_that_answered() {
        let chat = [
            said(Role::Reader, "Who is Paul?"),
            said(Role::Assistant, "A duke's son."),
        ];
        let kept = history(&chat);
        assert_eq!(kept.left_out, 0);
        assert_eq!(kept.turns.len(), 2);
        assert_eq!(kept.turns[1].model.as_deref(), Some("Claude Sonnet 5.5"));
        assert_eq!(history(&[]), History::default());
    }

    fn answered(id: &str, text: &str) -> Message {
        Message {
            id: id.into(),
            scope: Some(crate::tasks::model::Scope { up_to_chapter: None }),
            ..said(Role::Assistant, text)
        }
    }

    #[test]
    fn a_call_recalls_only_what_is_within_the_readers_place() {
        let chat = [
            said(Role::Reader, "Who is Paul?"),
            answered("early", "A duke's son."),
            said(Role::Reader, "Who dies at the end?"),
            answered("late", "The baron."),
            said(Role::Reader, "And before?"),
            said(Role::Assistant, "Nobody knows how far this one looked."),
        ];
        let texts = |ahead: &[&str]| -> Vec<String> {
            let ahead: HashSet<String> = ahead.iter().map(|id| (*id).to_owned()).collect();
            let turns = recalled(&chat, Some(&ahead));
            turns.into_iter().map(|turn| turn.text).collect()
        };
        assert_eq!(texts(&["late"]), ["Who is Paul?", "A duke's son."]);
        assert_eq!(
            texts(&["early", "late"]),
            Vec::<String>::new(),
            "started again from the front"
        );
        assert_eq!(texts(&[]).len(), 4);
        assert_eq!(
            recalled(&chat, None::<&HashSet<String>>).len(),
            6,
            "a chat about no book has no place"
        );
    }

    #[test]
    fn a_call_recalls_the_newest_of_a_long_chat_and_no_more_than_fits() {
        let long = "x".repeat(LONGEST);
        let mut chat: Vec<Message> = (0..30).map(|_| answered("m", &long)).collect();
        chat.push(said(Role::Reader, "The newest"));
        let kept = recalled(&chat, Some(&HashSet::<String>::new()));
        let size: usize = kept.iter().map(|turn| utf16::utf16_len(&turn.text)).sum();
        assert!(size <= RECALLED && kept.len() > 5, "{size} in {}", kept.len());
        assert_eq!(kept.last().unwrap().text, "The newest");
    }

    #[test]
    fn a_long_chat_keeps_its_first_question_and_its_newest_messages() {
        let long = "x".repeat(LONGEST + 5);
        let mut chat = vec![said(Role::Reader, "The first question")];
        chat.extend((0..12).map(|_| said(Role::Assistant, &long)));
        chat.push(said(Role::Reader, "The newest"));
        let kept = history(&chat);
        assert_eq!(kept.turns.first().map(|t| t.text.as_str()), Some("The first question"));
        assert_eq!(kept.turns.last().map(|t| t.text.as_str()), Some("The newest"));
        assert_eq!(kept.turns.len() + kept.left_out, chat.len());
        assert!(kept.left_out > 0);
        assert!(kept.turns[1].text.contains("Shortened from 12005 characters"));
    }
}
