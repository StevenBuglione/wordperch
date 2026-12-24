use std::time::{Duration, Instant};

use serde_json::Value;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::conversation::PICTURE;

use crate::tasks::model::Part;

const PATIENCE: Duration = Duration::from_secs(3);
const MOST_PICTURES: usize = 6;
const ENDS: [char; 4] = ['.', '?', '!', '…'];
pub(super) const LONGEST_SILENCE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy)]
pub(super) struct Sound {
    pub(super) began: Instant,
    pub(super) ends: Instant,
}

#[derive(Debug)]
pub(super) struct Said {
    pub(super) answer: u32,
    pub(super) text: String,
    pub(super) last: Option<Instant>,
    pub(super) aloud: bool,
    pub(super) sound: Option<Sound>,
    pub(super) cut: Option<(Instant, usize)>,
    pub(super) heard: Option<usize>,
    pub(super) pictures: Vec<Value>,
    pub(super) work: Vec<Part>,
}

const fn wordy(c: char) -> bool {
    !c.is_whitespace()
}

pub(in crate::voice::session) fn whole_words(text: &str, at: usize) -> &str {
    let taken = utf16::take(text, at).len();
    let (before, after) = text.split_at_checked(taken).unwrap_or((text, ""));
    if after.starts_with(wordy) && before.ends_with(wordy) {
        let start = before.rfind(char::is_whitespace).unwrap_or(0);
        return before.get(..start).unwrap_or_default();
    }
    before
}

impl Said {
    pub(super) fn new(answer: u32, aloud: bool) -> Self {
        Self {
            answer,
            text: String::new(),
            last: None,
            aloud,
            sound: None,
            cut: None,
            heard: None,
            pictures: Vec::new(),
            work: Vec::new(),
        }
    }

    fn length(&self) -> usize {
        utf16::utf16_len(&self.text)
    }

    pub(super) fn likely(&self, now: Instant) -> usize {
        let whole = self.length();
        if !self.aloud {
            return whole;
        }
        let Some(sound) = self.sound else { return 0 };
        let all = sound.ends.saturating_duration_since(sound.began).as_millis();
        let heard = now.saturating_duration_since(sound.began).as_millis();
        if heard >= all {
            return whole;
        }
        let part = u128::try_from(whole).unwrap_or(0).saturating_mul(heard);
        usize::try_from(part.checked_div(all).unwrap_or(0)).unwrap_or(whole)
    }

    pub(super) fn due(&self) -> Option<Instant> {
        if self.heard.is_some() {
            return self.last.or(self.cut.map(|(at, _)| at));
        }
        if let Some((at, _)) = self.cut {
            return Some(at + PATIENCE);
        }
        if self.text.is_empty() {
            return self.last.map(|last| last + LONGEST_SILENCE);
        }
        let ends = self.sound.map(|sound| sound.ends);
        self.last
            .map(|last| ends.map_or(last, |ends| ends.max(last)) + PATIENCE)
    }

    fn reached(&self) -> usize {
        let guess = self.cut.map_or_else(|| self.length(), |(_, guess)| guess);
        self.heard.unwrap_or(guess).min(self.length())
    }

    fn seen(&self, reached: usize) -> Vec<Value> {
        let number = |picture: &Value, key: &str| {
            let number = picture.get(key).and_then(Value::as_u64);
            number.and_then(|number| usize::try_from(number).ok())
        };
        let mut seen: Vec<Value> = Vec::new();
        for picture in &self.pictures {
            let at = number(picture, "at");
            let unheard = reached == 0 && number(picture, "sound").is_some_and(|sound| sound > 0);
            if unheard || at.is_none_or(|at| at > reached) {
                continue;
            }
            let mut picture = picture.clone();
            if let Some(Value::Object(model)) = picture.pointer_mut("/messages/0/createSurface/dataModel") {
                model.remove("ask");
            }
            seen.retain(|one| one.get("surface") != picture.get("surface"));
            seen.push(picture);
        }
        seen
    }

    pub(super) fn parts(self, kept: &mut Vec<Value>) -> Vec<Part> {
        let reached = self.reached();
        let words = whole_words(&self.text, reached);
        let stopped = words.len() < self.text.len();
        let words = utf16::trim(words);
        let open = stopped && !words.ends_with(ENDS);
        let text = format!("{words}{}", if open { "…" } else { "" });
        let same = |a: &Value, b: &Value| a["surface"] == b["surface"] && a["messages"] == b["messages"];
        let mut seen = once_quoted(self.seen(reached));
        seen.retain(|one| !kept.iter().any(|before| same(one, before)));
        let seen = seen.split_off(seen.len().saturating_sub(MOST_PICTURES));
        for one in &seen {
            kept.retain(|before| before["surface"] != one["surface"]);
            kept.push(one.clone());
        }
        let cited: Vec<Part> = seen.iter().filter_map(citation).collect();
        let shown = seen.into_iter().map(|data| Part::Card {
            kind: PICTURE.to_owned(),
            data,
        });
        let text = (!words.is_empty()).then_some(Part::Text { text });
        let work = self.work.into_iter();
        work.chain(text).chain(shown).chain(cited).collect()
    }
}

fn quoted_from(picture: &Value) -> Option<(&str, i64, i64)> {
    let place = picture.get("place").filter(|_| picture["source"] == "quoted")?;
    Some((
        place["href"].as_str()?,
        place["start"].as_i64()?,
        place["end"].as_i64()?,
    ))
}

fn once_quoted(pictures: Vec<Value>) -> Vec<Value> {
    let mut kept: Vec<Value> = Vec::new();
    for picture in pictures {
        if let Some((href, start, end)) = quoted_from(&picture) {
            let shared = |one: &Value| {
                quoted_from(one)
                    .filter(|(other, from, to)| *other == href && *from < end && start < *to)
                    .map(|(_, from, to)| to - from)
            };
            if kept.iter().filter_map(shared).any(|length| length > end - start) {
                continue;
            }
            kept.retain(|one| shared(one).is_none());
        }
        kept.push(picture);
    }
    kept
}

fn citation(picture: &Value) -> Option<Part> {
    let place = picture.get("place").filter(|_| picture["source"] == "quoted")?;
    let number = |value: &Value| value.as_i64().and_then(|n| i32::try_from(n).ok());
    let chapter = number(&picture["chapter"])?;
    Some(Part::Citation {
        label: format!("Chapter {chapter}"),
        chapter: Some(chapter),
        quote: picture["quote"].as_str().map(str::to_owned),
        before: None,
        after: None,
        href: place["href"].as_str().map(str::to_owned),
        start: number(&place["start"]),
        end: number(&place["end"]),
        n: None,
        origin: None,
        thread: None,
        message_id: None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SECOND: usize = 48_000;

    fn said(text: &str, seconds: usize, began: Instant) -> Said {
        Said {
            text: text.to_owned(),
            sound: Some(Sound {
                began,
                ends: began + Duration::from_millis(u64::try_from(seconds * SECOND / 48).unwrap()),
            }),
            ..Said::new(1, true)
        }
    }

    fn text(said: Said) -> Option<String> {
        said.parts(&mut Vec::new()).into_iter().find_map(|part| {
            if let Part::Text { text } = part {
                Some(text)
            } else {
                None
            }
        })
    }

    #[test]
    fn only_whole_words_that_were_heard_are_kept() {
        let began = Instant::now();
        let after = |millis: u64| {
            let mut one = said("Mara left the key. Jory took it.", 2, began);
            one.cut = Some((began, one.likely(began + Duration::from_millis(millis))));
            text(one)
        };
        assert_eq!(after(0), None, "nobody heard any of it");
        assert_eq!(after(700).as_deref(), Some("Mara left…"));
        assert_eq!(after(1_150).as_deref(), Some("Mara left the key."));
        assert_eq!(after(2_000).as_deref(), Some("Mara left the key. Jory took it."));
    }

    #[test]
    fn what_the_app_says_was_heard_wins_over_the_estimate() {
        let mut one = said("Mara left the key.", 2, Instant::now());
        one.cut = Some((Instant::now(), 18));
        one.heard = Some(9);
        assert_eq!(text(one).as_deref(), Some("Mara left…"));
    }

    #[test]
    fn an_answer_only_read_is_kept_as_far_as_it_was_shown() {
        let mut one = Said::new(1, false);
        one.text = "Mara left".to_owned();
        one.cut = Some((Instant::now(), one.likely(Instant::now())));
        assert_eq!(text(one).as_deref(), Some("Mara left"));
    }

    #[test]
    fn a_picture_nobody_reached_is_not_kept_and_a_changed_one_is_kept_once() {
        let picture = |surface: &str, at: usize, plain: &str| {
            json!({"type": "show", "answer": 1, "at": at, "surface": surface, "plain": plain, "messages": [], "source": "quoted",
                "chapter": 3, "quote": "left the key", "place": {"href": "c3.xhtml", "start": 4, "end": 16}})
        };
        let mut one = said("Mara left the key. Jory took it.", 2, Instant::now());
        one.heard = Some(18);
        one.pictures = vec![
            picture("a", 0, "first"),
            picture("a", 9, "second"),
            picture("b", 20, "never seen"),
        ];
        let parts = one.parts(&mut Vec::new());
        let shown: Vec<&str> = parts
            .iter()
            .filter_map(|part| {
                if let Part::Card { data, .. } = part {
                    data["plain"].as_str()
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(shown, ["second"]);
        assert!(matches!(
            &parts[2],
            Part::Citation {
                chapter: Some(3),
                start: Some(4),
                ..
            }
        ));
    }

    #[test]
    fn a_line_quoted_twice_is_kept_once_at_its_longest() {
        let line = |surface: &str, start: i64, end: i64, source: &str| {
            json!({"type": "show", "answer": 1, "at": 0, "surface": surface, "plain": surface, "messages": [],
                "source": source, "chapter": 2, "quote": "words", "place": {"href": "c2.xhtml", "start": start, "end": end}})
        };
        let kept = |pictures: Vec<Value>| -> Vec<String> {
            once_quoted(pictures)
                .iter()
                .filter_map(|picture| picture["surface"].as_str().map(str::to_owned))
                .collect()
        };
        let (short, long) = (line("heard", 10, 30, "quoted"), line("drawn", 10, 44, "quoted"));
        assert_eq!(kept(vec![short.clone(), long.clone()]), ["drawn"]);
        assert_eq!(kept(vec![long.clone(), short.clone()]), ["drawn"]);
        let next = line("next", 44, 60, "quoted");
        assert_eq!(kept(vec![long.clone(), next]), ["drawn", "next"]);
        assert_eq!(kept(vec![line("book", 10, 44, "known"), long]), ["book", "drawn"]);
    }
}
