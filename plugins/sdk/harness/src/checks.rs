use std::collections::BTreeSet;
use std::future::Future;

use serde_json::Value;

pub const PASSAGE: &str = "Mara left the key beside the river. Jory never said where.";
pub const WORDS: &str = "Why did Mara leave the key with Jory?";
pub const LONG: &str = "Tell me the whole story.";
pub const ENDLESS: &str = "Read to me until I talk.";
pub const PAUSE: usize = 2_400;
const PIECE: usize = 480;
const LONG_PIECES: usize = 60;
const PATIENCE: usize = 40;

pub fn speech(words: &str, finished: bool) -> Vec<u8> {
    let pause = if finished { PAUSE } else { 0 };
    let samples = words.encode_utf16().map(|unit| unit.clamp(1, 0x7fff));
    let samples = samples.chain(std::iter::repeat_n(0, pause));
    samples.flat_map(u16::to_le_bytes).collect()
}

pub fn asks(line: &str, action: &str) -> bool {
    let said = line.to_lowercase();
    said.contains(action) && !["don't", "do not", "never", "not "].iter().any(|no| said.contains(no))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caught {
    Piece(String),
    Line(String),
}

#[derive(Debug, Default)]
pub struct Listener {
    words: String,
    quiet: usize,
}

impl Listener {
    pub fn hear(&mut self, pcm: &[u8]) -> Vec<Caught> {
        let mut caught = Vec::new();
        for pair in pcm.as_chunks::<2>().0 {
            let sample = u16::from_le_bytes(*pair);
            caught.extend(if sample == 0 { self.pause() } else { self.word(sample) });
        }
        caught
    }

    fn pause(&mut self) -> Option<Caught> {
        self.quiet += 1;
        let finished = self.quiet >= PAUSE && !self.words.is_empty();
        finished.then(|| Caught::Line(std::mem::take(&mut self.words)))
    }

    fn word(&mut self, sample: u16) -> Option<Caught> {
        self.quiet = 0;
        self.words.extend(char::decode_utf16([sample]).filter_map(Result::ok));
        self.words.ends_with(' ').then(|| Caught::Piece(self.words.clone()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub pieces: Vec<String>,
    pub text: String,
    pub sound: Vec<Vec<u8>>,
    pub action: Option<String>,
}

pub fn reply(context: &str, line: &str, count: u16, offered: &[String]) -> Reply {
    let first = PASSAGE.split('.').next().filter(|first| context.contains(first));
    let text = format!("In the passage: {}.", first.unwrap_or("nothing"));
    let sound: Vec<u8> = std::iter::repeat_n(count, PIECE).flat_map(u16::to_le_bytes).collect();
    let length = if line == LONG || line == ENDLESS {
        LONG_PIECES
    } else {
        1
    };
    Reply {
        pieces: text.split_inclusive(' ').map(str::to_owned).collect(),
        text,
        sound: vec![sound; length],
        action: offered.iter().find(|action| asks(line, action)).cloned(),
    }
}

pub trait Service {
    fn hears(&mut self, message: &Value) -> Vec<Value>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Heard { turn: u32, text: String, last: bool },
    Answer { answer: u32, text: String, last: bool },
    Audio { answer: u32, pcm: Vec<u8> },
    Proposed { action: String, turn: u32 },
    Thought { text: String, last: bool },
    Work { id: String, running: bool },
    Ended { failed: bool },
}

pub trait Talk {
    fn text(&mut self, words: &str) -> impl Future<Output = ()>;
    fn audio(&mut self, pcm: Vec<u8>) -> impl Future<Output = ()>;
    fn interrupt(&mut self) -> impl Future<Output = ()>;
    fn stop(&mut self) -> impl Future<Output = ()>;
    fn lose_connection(&mut self) -> impl Future<Output = ()>;
    fn next(&mut self) -> impl Future<Output = Option<Event>>;
}

pub trait Agent {
    type Talk: Talk;
    fn open(&self, offered: &[String]) -> impl Future<Output = Self::Talk>;
    fn actions(&self) -> Vec<String>;
    fn typed(&self) -> bool {
        true
    }
    fn thinks(&self) -> bool {
        false
    }
    fn opens(&self) -> bool {
        false
    }
}

const fn answered(event: &Event) -> bool {
    matches!(event, Event::Answer { last: true, .. })
}

const fn thinks(event: &Event) -> bool {
    matches!(event, Event::Thought { .. })
}

const fn sounded(event: &Event) -> bool {
    matches!(event, Event::Audio { .. })
}

async fn until(talk: &mut impl Talk, what: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut events = Vec::new();
    let mut quiet = 0;
    while !events.last().is_some_and(&what) {
        match talk.next().await {
            Some(event) => events.push(event),
            None => quiet += 1,
        }
        assert!(quiet < PATIENCE, "the event never came; there were {events:?}");
    }
    events
}

async fn settle(talk: &mut impl Talk) -> Vec<Event> {
    let mut events = Vec::new();
    while let Some(event) = talk.next().await {
        events.push(event);
    }
    events
}

async fn say(talk: &mut impl Talk, words: &str) -> Vec<Event> {
    talk.audio(speech(words, true)).await;
    let mut events = until(talk, answered).await;
    events.extend(settle(talk).await);
    events
}

fn turns(events: &[Event]) -> Vec<(u32, &str, bool)> {
    let heard = events.iter().filter_map(|event| {
        if let Event::Heard { turn, text, last } = event {
            Some((*turn, text.as_str(), *last))
        } else {
            None
        }
    });
    heard.collect()
}

fn proposals(events: &[Event]) -> Vec<(&str, u32)> {
    let proposed = events.iter().filter_map(|event| {
        if let Event::Proposed { action, turn } = event {
            Some((action.as_str(), *turn))
        } else {
            None
        }
    });
    proposed.collect()
}

fn answers(events: &[Event]) -> BTreeSet<u32> {
    let numbers = events.iter().filter_map(|event| {
        if let Event::Answer { answer, .. } | Event::Audio { answer, .. } = event {
            Some(*answer)
        } else {
            None
        }
    });
    numbers.collect()
}

pub async fn a_finished_turn_is_heard_whole_then_answered_in_words_and_sound(agent: &impl Agent) {
    let mut talk = agent.open(&[]).await;
    let events = say(&mut talk, WORDS).await;
    let heard = turns(&events);
    let whole: Vec<_> = heard.iter().filter(|(_, _, last)| *last).collect();
    assert!(
        matches!(whole.as_slice(), [(_, line, _)] if line.trim() == WORDS),
        "one whole line, not {whole:?}"
    );
    assert_eq!(
        heard.iter().map(|(turn, ..)| turn).collect::<BTreeSet<_>>().len(),
        1,
        "a turn's pieces share its number"
    );
    let at = events
        .iter()
        .position(|event| matches!(event, Event::Heard { last: true, .. }));
    let first = events
        .iter()
        .position(|event| matches!(event, Event::Answer { .. } | Event::Audio { .. }));
    assert!(at < first, "heard before it is answered");
    let whole = events.iter().filter(|event| answered(event));
    let said: Vec<&Event> = whole.collect();
    assert!(
        matches!(said.as_slice(), [Event::Answer { text, .. }] if text.contains("Mara left the key")),
        "one whole answer about the passage, not {said:?}"
    );
    let sound: Vec<&Event> = events.iter().filter(|event| sounded(event)).collect();
    let samples = |event: &&Event| matches!(event, Event::Audio { pcm, .. } if !pcm.is_empty() && pcm.len() % 2 == 0);
    assert!(!sound.is_empty() && sound.iter().all(samples), "whole 16-bit samples");
    assert_eq!(
        answers(&events).len(),
        1,
        "an answer's words and sound share its number"
    );
    assert_eq!(proposals(&events), [], "no action when none is offered");
}

pub async fn an_unfinished_turn_is_never_answered(agent: &impl Agent) {
    let mut talk = agent.open(&agent.actions()).await;
    talk.audio(speech(WORDS, false)).await;
    let events = settle(&mut talk).await;
    assert!(
        events
            .iter()
            .all(|event| matches!(event, Event::Heard { last: false, .. })),
        "a turn the reader hasn't finished gets no answer, but there were {events:?}"
    );
}

pub async fn a_typed_line_is_answered_like_speech_and_each_answer_has_its_own_number(agent: &impl Agent) {
    if !agent.typed() {
        return;
    }
    let mut talk = agent.open(&[]).await;
    talk.text(WORDS).await;
    let mut first = until(&mut talk, answered).await;
    first.extend(settle(&mut talk).await);
    assert!(first.iter().any(sounded), "a typed question is answered aloud too");
    let second = say(&mut talk, WORDS).await;
    let (first, second) = (answers(&first), answers(&second));
    assert_eq!((first.len(), second.len()), (1, 1));
    assert!(first < second, "answers are numbered in order: {first:?}, {second:?}");
}

pub async fn an_agent_that_opens_speaks_first_and_can_be_talked_over(agent: &impl Agent) {
    if !agent.opens() {
        return;
    }
    let mut talk = agent.open(&[]).await;
    talk.text(LONG).await;
    let opening = until(&mut talk, sounded).await;
    let begun = answers(&opening);
    assert_eq!(
        begun.len(),
        1,
        "it speaks before the reader has said a word: {opening:?}"
    );
    talk.audio(speech(WORDS, true)).await;
    let mut events = Vec::new();
    while answers(&events).is_subset(&begun) || !events.last().is_some_and(answered) {
        events.extend(until(&mut talk, |_| true).await);
    }
    let asked = turns(&events)
        .iter()
        .any(|(_, line, last)| *last && line.trim() == WORDS);
    assert!(asked, "a question over the opening is heard: {events:?}");
}

pub async fn ending_ends_once_and_nothing_arrives_after(agent: &impl Agent) {
    let mut talk = agent.open(&[]).await;
    say(&mut talk, WORDS).await;
    talk.stop().await;
    let mut events = until(&mut talk, |event| matches!(event, Event::Ended { .. })).await;
    talk.audio(speech(WORDS, true)).await;
    events.extend(settle(&mut talk).await);
    assert_eq!(
        events,
        [Event::Ended { failed: false }],
        "an end the reader asked for is no failure, comes once and is last"
    );
}

pub async fn a_stopped_answer_never_comes_back(agent: &impl Agent) {
    let mut talk = agent.open(&[]).await;
    talk.audio(speech(LONG, true)).await;
    let before = answers(&until(&mut talk, sounded).await);
    talk.interrupt().await;
    talk.audio(speech(WORDS, true)).await;
    let mut events = until(&mut talk, answered).await;
    events.extend(settle(&mut talk).await);
    assert!(
        answers(&events).is_disjoint(&before),
        "answer {before:?} was stopped, but it came back"
    );
    let first = 1_u16.to_le_bytes();
    let late = |event: &&Event| matches!(event, Event::Audio { pcm, .. } if pcm.starts_with(&first));
    assert_eq!(events.iter().filter(late).count(), 0, "late sound under a new number");
    assert!(events.iter().any(sounded), "the next question is answered aloud");
}

pub async fn talking_over_an_answer_begins_a_new_turn_before_its_own_answer(agent: &impl Agent) {
    let mut talk = agent.open(&[]).await;
    talk.audio(speech(LONG, true)).await;
    let first = until(&mut talk, sounded).await;
    let (turn, before) = (turns(&first).last().map(|(turn, ..)| *turn), answers(&first));
    talk.audio(speech(WORDS, true)).await;
    let mut events = Vec::new();
    while answers(&events).difference(&before).count() == 0 || !events.last().is_some_and(answered) {
        events.extend(until(&mut talk, |_| true).await);
    }
    events.extend(settle(&mut talk).await);
    let begins = events
        .iter()
        .position(|event| matches!(event, Event::Heard { turn: next, .. } if Some(*next) > turn));
    let replies = events.iter().position(
        |event| matches!(event, Event::Answer { answer, .. } | Event::Audio { answer, .. } if !before.contains(answer)),
    );
    assert!(
        begins.is_some() && begins < replies,
        "the reader's turn begins first: {begins:?}, {replies:?}"
    );
    assert!(
        answers(&events).iter().next_back() > before.iter().next_back(),
        "the reply has a number of its own"
    );
}

pub async fn a_dropped_connection_ends_the_conversation_as_a_failure(agent: &impl Agent) {
    let mut talk = agent.open(&[]).await;
    talk.lose_connection().await;
    let events = until(&mut talk, |event| matches!(event, Event::Ended { .. })).await;
    assert_eq!(events.last(), Some(&Event::Ended { failed: true }));
}

pub async fn a_finished_turn_that_asks_proposes_its_action_once_for_that_turn(agent: &impl Agent) {
    let actions = agent.actions();
    for action in &actions {
        let mut talk = agent.open(&actions).await;
        for _ in 0..2 {
            let events = say(&mut talk, &format!("Please {action} this page.")).await;
            let turn = turns(&events)
                .iter()
                .rev()
                .find(|(_, _, last)| *last)
                .map(|(turn, ..)| *turn);
            let proposed = proposals(&events);
            assert!(
                matches!(proposed.as_slice(), [(name, from)] if name == action && Some(*from) == turn),
                "one proposal for turn {turn:?}, not {proposed:?}"
            );
        }
    }
}

pub async fn an_unfinished_declined_or_unrelated_turn_proposes_nothing(agent: &impl Agent) {
    let actions = agent.actions();
    for action in &actions {
        for (words, finished) in [
            (format!("Please {action} this page."), false),
            (format!("Don't {action} this yet."), true),
            ("What happens next?".to_owned(), true),
        ] {
            let mut talk = agent.open(&actions).await;
            talk.audio(speech(&words, finished)).await;
            let events = settle(&mut talk).await;
            assert_eq!(proposals(&events), [], "'{words}', finished: {finished}");
        }
    }
}

pub async fn an_action_wordperch_did_not_offer_is_never_proposed(agent: &impl Agent) {
    let actions = agent.actions();
    for action in &actions {
        let others: Vec<String> = actions.iter().filter(|other| *other != action).cloned().collect();
        let mut talk = agent.open(&others).await;
        let events = say(&mut talk, &format!("Please {action} this page.")).await;
        assert!(proposals(&events).iter().all(|(name, _)| name != action), "{action}");
    }
}

fn stray(events: &[Event]) -> Option<&Event> {
    let mut working = BTreeSet::new();
    events.iter().find(|event| {
        if let Event::Work { id, running } = event {
            working.remove(id);
            working.extend(running.then_some(id));
        }
        thinks(event) && working.is_empty()
    })
}

fn thought(event: &Event) -> Option<&str> {
    if let Event::Thought { text, .. } = event {
        Some(text.trim()).filter(|text| !text.is_empty())
    } else {
        None
    }
}

pub async fn thinking_is_shown_while_it_works_and_never_said(agent: &impl Agent) {
    let mut talk = agent.open(&[]).await;
    let events = say(&mut talk, WORDS).await;
    let thoughts: Vec<&str> = events.iter().filter_map(thought).collect();
    assert_eq!(
        !thoughts.is_empty(),
        agent.thinks(),
        "the manifest says whether it shows its thinking; there were {thoughts:?}"
    );
    assert_eq!(stray(&events), None, "thinking belongs to work that is under way");
    let first = events.iter().position(thinks);
    assert!(
        first.is_none() || first < events.iter().position(answered),
        "thinking arrives before the answer is whole"
    );
    let said = events.iter().find(
        |event| matches!(event, Event::Answer { text, .. } if thoughts.iter().any(|thought| text.contains(thought))),
    );
    assert_eq!(said, None, "thinking is never part of the answer");
}

pub async fn thinking_stops_with_the_reader(agent: &impl Agent) {
    if !agent.thinks() {
        return;
    }
    let mut talk = agent.open(&[]).await;
    talk.audio(speech(LONG, true)).await;
    until(&mut talk, thinks).await;
    talk.interrupt().await;
    let late = settle(&mut talk).await;
    assert!(!late.iter().any(thinks), "stopped, but it went on: {late:?}");
    let events = say(&mut talk, WORDS).await;
    assert!(events.iter().any(thinks), "the next question is worked on again");
    assert_eq!(stray(&events), None, "thinking belongs to work that is under way");
}

#[macro_export]
macro_rules! voice_agent_checks {
    ($agent:expr, $run:path) => {
        $crate::voice_agent_checks!(@each $agent, $run;
            a_finished_turn_is_heard_whole_then_answered_in_words_and_sound,
            an_unfinished_turn_is_never_answered,
            a_typed_line_is_answered_like_speech_and_each_answer_has_its_own_number,
            an_agent_that_opens_speaks_first_and_can_be_talked_over,
            ending_ends_once_and_nothing_arrives_after,
            a_stopped_answer_never_comes_back,
            talking_over_an_answer_begins_a_new_turn_before_its_own_answer,
            a_dropped_connection_ends_the_conversation_as_a_failure,
            a_finished_turn_that_asks_proposes_its_action_once_for_that_turn,
            an_unfinished_declined_or_unrelated_turn_proposes_nothing,
            an_action_wordperch_did_not_offer_is_never_proposed,
            thinking_is_shown_while_it_works_and_never_said,
            thinking_stops_with_the_reader,
        );
    };
    (@each $agent:expr, $run:path; $($check:ident),* $(,)?) => {
        $(
            #[test]
            fn $check() {
                $run(async { $crate::checks::$check(&$agent.await).await });
            }
        )*
    };
}
