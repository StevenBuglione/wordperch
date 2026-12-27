use wordperch_core::utf16;

use super::{MAX_CALLS, MAX_REASONING, MAX_TRAILS};
use wordperch_providers_api::turns::{Card, short};

use crate::tasks::model::{Part, ReasoningSource, ReasoningState, ToolCall, ToolState};

#[derive(Debug, Default)]
pub(crate) struct Trail {
    did: Vec<Did>,
    calls: usize,
    reasoning_units: usize,
    started_at: Option<i64>,
    ended_at: Option<i64>,
    cards: Vec<Card>,
}

#[derive(Debug)]
enum Did {
    Thought {
        text: String,
        source: ReasoningSource,
        at: i64,
    },
    Called {
        call: ToolCall,
        at: i64,
    },
}

const UNFINISHED: &str = "Not finished";

fn seconds(from: i64, to: i64) -> i32 {
    i32::try_from((to - from + 500) / 1000).unwrap_or(i32::MAX)
}

impl Trail {
    pub(crate) fn thought(&mut self, delta: &str, from: ReasoningSource, now: i64) {
        self.started_at.get_or_insert(now);
        let kept = utf16::take(delta, MAX_REASONING.saturating_sub(self.reasoning_units));
        self.reasoning_units += utf16::utf16_len(&kept);
        match self.did.last_mut() {
            Some(Did::Thought { text, source, .. }) if *source == from => text.push_str(&kept),
            _ if utf16::is_blank(&kept) => {}
            _ => self.did.push(Did::Thought {
                text: kept.into_owned(),
                source: from,
                at: now,
            }),
        }
    }

    pub(crate) fn answered(&mut self, at: i64) {
        if self.started_at.is_some() && self.ended_at.is_none() {
            self.ended_at = Some(at);
        }
    }

    pub(crate) fn call(&mut self, call: ToolCall, now: i64) -> ToolCall {
        let mut call = short(call);
        let known = self.did.iter_mut().find_map(|did| match did {
            Did::Called { call: known, at } if known.call_id == call.call_id => Some((known, *at)),
            Did::Called { .. } | Did::Thought { .. } => None,
        });
        if let Some((known, at)) = known {
            if call.state != ToolState::Running && call.seconds.is_none() {
                call.seconds = Some(seconds(at, now)).filter(|taken| *taken > 0);
            }
            *known = call.clone();
        } else if self.calls < MAX_CALLS {
            self.calls += 1;
            self.did.push(Did::Called {
                call: call.clone(),
                at: now,
            });
        }
        call
    }

    pub(crate) fn card(&mut self, card: Card) {
        self.cards
            .retain(|known| (known.kind, &known.id) != (card.kind, &card.id));
        self.cards.push(card);
    }

    pub(crate) fn cards(&self) -> Vec<Part> {
        let part = |card: &Card| Part::Card {
            kind: card.kind.to_owned(),
            data: card.data.clone(),
        };
        self.cards.iter().map(part).collect()
    }

    pub(crate) fn parts(&self, now: i64) -> Vec<Part> {
        let mut whole = self
            .started_at
            .map(|started| seconds(started, self.ended_at.unwrap_or(now)).max(1));
        let part = |did: &Did| match did {
            Did::Thought { text, source, at } => Part::Reasoning {
                text: utf16::trim(text).to_owned(),
                seconds: whole.take(),
                state: ReasoningState::Done,
                source: *source,
                started_at: Some(*at),
            },
            Did::Called { call, .. } => {
                let mut call = call.clone();
                if call.state == ToolState::Running {
                    call.state = ToolState::Failed;
                    call.result.get_or_insert_with(|| UNFINISHED.to_owned());
                }
                Part::ToolCall(call)
            }
        };
        self.did.iter().map(part).collect()
    }
}

#[derive(Debug, Default)]
pub(super) struct Trails(Vec<(String, Trail)>);

impl Trails {
    pub(super) fn get_or_insert(&mut self, id: &str) -> Option<&mut Trail> {
        let at = if let Some(at) = self.0.iter().position(|(k, _)| k == id) {
            at
        } else {
            self.0.push((id.to_owned(), Trail::default()));
            if self.0.len() > MAX_TRAILS {
                self.0.remove(0);
            }
            self.0.len() - 1
        };
        self.0.get_mut(at).map(|(_, trail)| trail)
    }

    pub(super) fn get(&mut self, id: &str) -> Option<&mut Trail> {
        self.0.iter_mut().find(|(k, _)| k == id).map(|(_, t)| t)
    }

    pub(super) fn remove(&mut self, id: &str) -> Option<Trail> {
        let at = self.0.iter().position(|(k, _)| k == id)?;
        Some(self.0.remove(at).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMARY: ReasoningSource = ReasoningSource::Summary;

    fn call(id: &str, state: ToolState) -> ToolCall {
        ToolCall {
            call_id: id.into(),
            tool: "get_chapter".into(),
            label: id.into(),
            input: String::new(),
            state,
            result: None,
            count: None,
            chars: None,
            seconds: None,
        }
    }

    fn told(trail: &Trail) -> Vec<(String, Option<i32>)> {
        let parts = trail.parts(99_000).into_iter().map(|part| {
            if let Part::Reasoning { text, seconds, .. } = part {
                (text, seconds)
            } else if let Part::ToolCall(call) = part {
                (format!("{} {:?}", call.call_id, call.state), call.seconds)
            } else {
                (format!("{part:?}"), None)
            }
        });
        parts.collect()
    }

    #[test]
    fn thinking_and_steps_stay_in_the_order_they_happened() {
        let mut trail = Trail::default();
        trail.thought("Let me ", SUMMARY, 1_000);
        trail.thought("look.", SUMMARY, 2_000);
        trail.call(call("one", ToolState::Running), 3_000);
        trail.call(call("two", ToolState::Running), 3_000);
        trail.thought("\n\nWhile that runs. ", SUMMARY, 4_000);
        trail.call(call("one", ToolState::Done), 5_000);
        trail.thought("Found it.", SUMMARY, 6_000);
        trail.answered(13_000);
        let line = |text: &str, seconds: Option<i32>| (text.to_owned(), seconds);
        assert_eq!(
            told(&trail),
            [
                line("Let me look.", Some(12)),
                line("one Done", Some(2)),
                line("two Failed", None),
                line("While that runs. Found it.", None),
            ],
            "a step keeps its place when it ends, and the time is told once, for all of the thinking"
        );
    }

    #[test]
    fn a_summary_is_never_joined_to_the_models_own_words() {
        let mut trail = Trail::default();
        trail.thought("Own words.", ReasoningSource::Raw, 0);
        trail.thought("A summary.", SUMMARY, 0);
        let sources: Vec<ReasoningSource> = trail
            .parts(0)
            .iter()
            .filter_map(|part| {
                if let Part::Reasoning { source, .. } = part {
                    Some(*source)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(sources, [ReasoningSource::Raw, SUMMARY]);
    }

    #[test]
    fn an_answers_thinking_has_one_limit_however_many_blocks_it_has() {
        let mut trail = Trail::default();
        for id in 0..4 {
            trail.thought(&"a".repeat(MAX_REASONING / 2), SUMMARY, 0);
            trail.call(call(&id.to_string(), ToolState::Done), 0);
        }
        let kept: usize = told(&trail)
            .iter()
            .filter(|(text, _)| text.starts_with('a'))
            .map(|(text, _)| text.len())
            .sum();
        assert_eq!((kept, trail.parts(0).len()), (MAX_REASONING, 6), "no empty blocks");
    }
}
