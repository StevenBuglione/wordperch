use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_intelligence::voice::session::{Limits, Lost, Reading};
use wordperch_intelligence::voice::{Incoming, Outgoing};
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::checks::{ENDLESS, WORDS, speech};
use wordperch_voice_api::{Abilities, About, Opened, Pending, Refusal, VoiceAgent};

use crate::agents::endpoint;
use crate::sessions::until;
use crate::world::{Device, World, base64, unmoved, world};

const QUIET: Duration = Duration::from_millis(300);
const NONE: [&Value; 0] = [];
const FALSE_START: &str = " ";

#[derive(Debug)]
struct Polite {
    agent: Arc<dyn VoiceAgent>,
    abilities: Abilities,
}

impl VoiceAgent for Polite {
    fn about(&self) -> &About {
        self.agent.about()
    }

    fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    fn refusal<'a>(&'a self, reader: &'a str) -> Pending<'a, Option<Refusal>> {
        self.agent.refusal(reader)
    }

    fn open<'a>(
        &'a self,
        reader: &'a str,
        talk: wordperch_harness_api::Conversation,
        behind: Option<wordperch_voice_api::Behind>,
    ) -> Pending<'a, Opened> {
        self.agent.open(reader, talk, behind)
    }
}

async fn begin(world: &World, server: &VoiceServer) -> Device {
    began(world.live_with(endpoint(server, Some(KEY)).await, Limits::default())).await
}

async fn began(mut device: Device) -> Device {
    assert_eq!(
        device.json().await,
        json!({"type": "connected", "numbered": true, "actions": ["bookmark"], "live": true})
    );
    device
}

pub(crate) async fn say(device: &Device, words: &str) {
    device.to.send(Incoming::Binary(speech(words, true))).await.unwrap();
}

pub(crate) async fn rest(device: &mut Device) -> Vec<Value> {
    let mut frames = Vec::new();
    while let Ok(Some(frame)) = tokio::time::timeout(QUIET, device.from.recv()).await {
        frames.push(match frame {
            Outgoing::Text(text) => serde_json::from_str(&text).unwrap(),
            Outgoing::Binary(pcm) => json!({"type": "sound", "answer": pcm[0]}),
            Outgoing::Close(code, reason) => json!({"type": "close", "code": code, "reason": reason}),
        });
    }
    frames
}

pub(crate) fn sound_sent(server: &VoiceServer) -> usize {
    let sent = server.heard();
    sent.iter().filter(|m| m["type"] == "input_audio_buffer.append").count()
}

pub(crate) fn of<'a>(frames: &'a [Value], kind: &str) -> Vec<&'a Value> {
    frames.iter().filter(|frame| frame["type"] == kind).collect()
}

#[tokio::test]
async fn one_start_carries_several_turns_without_another_listen() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    for turn in 1..=3 {
        say(&device, WORDS).await;
        let frames = until(&mut device, "answer").await;
        assert_eq!(
            frames[0],
            json!({"type": "speech", "turn": turn, "answer": turn - 1}),
            "{frames:?}"
        );
        let heard = of(&frames, "heard");
        assert!(heard.iter().all(|frame| frame["turn"] == turn), "{heard:?}");
        assert_eq!(heard.last().unwrap()["text"], WORDS);
        assert_eq!(frames.last().unwrap()["answer"], turn);
        assert_ne!(of(&frames, "sound"), NONE);
    }
    device.say(json!({"type": "end"})).await;
    device.ended("ended").await;
}

#[tokio::test]
async fn nothing_is_passed_on_before_the_start_while_muted_or_after_the_end() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    say(&device, WORDS).await;
    assert_eq!(rest(&mut device).await, Vec::<Value>::new());
    assert_eq!(sound_sent(&server), 0, "before the reader starts");

    device.say(json!({"type": "listen"})).await;
    say(&device, WORDS).await;
    until(&mut device, "answer").await;
    device.say(json!({"type": "mute"})).await;
    rest(&mut device).await;
    let before = server.heard().len();
    say(&device, WORDS).await;
    device.say(json!({"type": "mute"})).await;
    assert_eq!(rest(&mut device).await, Vec::<Value>::new());
    assert_eq!(server.heard().len(), before, "while muted");

    device.say(json!({"type": "listen"})).await;
    say(&device, WORDS).await;
    until(&mut device, "answer").await;
    let before = sound_sent(&server);
    device.say(json!({"type": "end"})).await;
    drop(device.to.send(Incoming::Binary(speech(WORDS, true))).await);
    device.ended("ended").await;
    assert_eq!(sound_sent(&server), before, "after the end");
}

#[tokio::test]
async fn muting_lets_the_voice_answer_what_was_already_said() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    let unfinished = speech(WORDS, false);
    device.to.send(Incoming::Binary(unfinished)).await.unwrap();
    device.say(json!({"type": "mute"})).await;
    let frames = until(&mut device, "answer").await;
    assert_eq!(of(&frames, "heard").last().unwrap()["text"], WORDS);
    let sent = server.heard();
    let last = sent.iter().rev().find_map(|message| message["audio"].as_str());
    assert_eq!(
        last,
        Some(base64(&vec![0; 24_000]).as_str()),
        "only silence follows a mute"
    );
}

#[tokio::test]
async fn talking_over_an_answer_stops_it_and_late_sound_never_arrives() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    say(&device, ENDLESS).await;
    until(&mut device, "sound").await;
    for turn in 2..=4 {
        say(&device, if turn == 4 { WORDS } else { ENDLESS }).await;
        let speech = until(&mut device, "speech").await.pop().unwrap();
        assert_eq!(speech, json!({"type": "speech", "turn": turn, "answer": turn - 1}));
        let frames = until(&mut device, "sound").await;
        let old = frames.iter().filter(|frame| frame["answer"] == json!(turn - 1));
        assert_eq!(old.count(), 0, "answer {} went on: {frames:?}", turn - 1);
        assert_eq!(frames.last().unwrap()["answer"], turn);
    }
    let sent = server.heard();
    assert!(sent.iter().any(|m| {
        m["type"] == "conversation.item.truncate"
            && m["item_id"] == "said-1"
            && m["audio_end_ms"]
                .as_u64()
                .is_some_and(|heard| (50..500).contains(&heard))
    }));
}

#[tokio::test]
async fn a_false_start_silences_the_answer_and_leaves_the_conversation_open() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    say(&device, ENDLESS).await;
    until(&mut device, "sound").await;
    rest(&mut device).await;
    say(&device, FALSE_START).await;
    assert_eq!(
        rest(&mut device).await,
        [
            json!({"type": "speech", "turn": 2, "answer": 1}),
            json!({"type": "heard", "text": "", "final": true, "turn": 2})
        ]
    );
    say(&device, WORDS).await;
    let frames = until(&mut device, "answer").await;
    assert_eq!(frames.last().unwrap()["answer"], 2);
}

#[tokio::test]
async fn stop_keeps_the_microphone_open_and_the_next_words_are_answered() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    say(&device, ENDLESS).await;
    until(&mut device, "sound").await;
    device.say(json!({"type": "cancel"})).await;
    until(&mut device, "stopped").await;
    assert_eq!(rest(&mut device).await, Vec::<Value>::new());
    say(&device, WORDS).await;
    let frames = until(&mut device, "answer").await;
    assert_eq!(frames.last().unwrap()["answer"], 2);
}

#[tokio::test]
async fn an_agent_that_cannot_be_interrupted_takes_turns() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    let abilities = Abilities {
        interrupts: false,
        ..agent.abilities().clone()
    };
    let polite = Arc::new(Polite { agent, abilities });
    let mut device = began(world.live_with(polite, Limits::default())).await;
    device.say(json!({"type": "listen"})).await;
    say(&device, ENDLESS).await;
    until(&mut device, "sound").await;
    let before = sound_sent(&server);
    say(&device, WORDS).await;
    assert_eq!(of(&rest(&mut device).await, "speech"), NONE);
    assert_eq!(sound_sent(&server), before, "it hears nothing while it answers");
    device.say(json!({"type": "cancel"})).await;
    until(&mut device, "stopped").await;
    for answer in 2..=3 {
        say(&device, WORDS).await;
        let frames = until(&mut device, "answer").await;
        assert_eq!(frames.last().unwrap()["answer"], answer);
    }
}

#[tokio::test]
async fn a_piece_from_a_voice_that_hands_its_words_over_early_is_marked() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    for early in [true, false] {
        let agent = endpoint(&server, Some(KEY)).await;
        let abilities = Abilities {
            speaks_last: early,
            ..agent.abilities().clone()
        };
        let agent = Arc::new(Polite { agent, abilities });
        let mut device = began(world.live_with(agent, Limits::default())).await;
        device.say(json!({"type": "listen"})).await;
        for (words, piece) in [("Who is the", early), ("Who is the keeper of it?", false)] {
            say(&device, words).await;
            let frames = until(&mut device, "answer").await;
            let heard = of(&frames, "heard");
            let last = heard.last().unwrap();
            assert_eq!((&last["text"], &last["final"]), (&json!(words), &json!(true)));
            assert_eq!(last.get("cut").is_some(), piece, "{last}");
            rest(&mut device).await;
        }
    }
}

#[tokio::test]
async fn text_only_replies_can_be_talked_over_too() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "replies", "mode": "text"})).await;
    device.say(json!({"type": "listen"})).await;
    say(&device, ENDLESS).await;
    let first = rest(&mut device).await;
    assert_eq!(of(&first, "sound"), NONE);
    assert_ne!(of(&first, "answer"), NONE);
    say(&device, WORDS).await;
    let frames = until(&mut device, "answer").await;
    assert_eq!(frames[0], json!({"type": "speech", "turn": 2, "answer": 1}));
    assert_eq!(of(&frames, "sound"), NONE);
}

#[tokio::test]
async fn silence_with_an_open_microphone_ends_the_conversation() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let limits = Limits {
        max: 60,
        idle: 2,
        listen: 1,
        recheck: 10,
        quiet: 10,
    };
    let mut device = began(world.live_with(endpoint(&server, Some(KEY)).await, limits)).await;
    device.say(json!({"type": "listen"})).await;
    tokio::time::sleep(Duration::from_millis(1_200)).await;
    say(&device, WORDS).await;
    let frames = until(&mut device, "answer").await;
    assert_eq!(
        of(&frames, "heard").last().unwrap()["text"],
        WORDS,
        "no listening window"
    );
    device.ended("idle").await;
}

#[tokio::test]
async fn words_the_voice_never_took_as_a_turn_are_said_to_be_missed() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    let hum: Vec<u8> = 4_000_i16.to_le_bytes().repeat(24_000);
    device.to.send(Incoming::Binary(hum)).await.unwrap();
    assert_eq!(until(&mut device, "missed").await, [json!({"type": "missed"})]);
    say(&device, WORDS).await;
    let frames = until(&mut device, "answer").await;
    assert!(of(&frames, "missed").is_empty(), "{frames:?}");
}

#[tokio::test]
async fn a_reader_who_lost_the_use_of_ai_in_the_call_is_told_that_and_not_that_words_were_missed() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let allowed = Arc::new(AtomicBool::new(true));
    let held = Arc::clone(&allowed);
    let reading = Reading {
        lost: Arc::new(move || (!held.load(Ordering::SeqCst)).then_some(Lost::Ai)),
        ..unmoved()
    };
    let mut device = began(world.live_reading(endpoint(&server, Some(KEY)).await, reading)).await;
    device.say(json!({"type": "listen"})).await;
    let hum: Vec<u8> = 4_000_i16.to_le_bytes().repeat(24_000);
    device.to.send(Incoming::Binary(hum)).await.unwrap();
    tokio::time::sleep(Duration::from_secs(7)).await;
    allowed.store(false, Ordering::SeqCst);
    let frames = until(&mut device, "dropped").await;
    assert_eq!(frames.last().unwrap()["code"], "permission_denied");
    assert!(of(&frames, "missed").is_empty(), "{frames:?}");
}

#[tokio::test]
async fn a_call_ends_when_its_voice_is_gone() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let there = Arc::new(AtomicBool::new(true));
    let held = Arc::clone(&there);
    let reading = Reading {
        lost: Arc::new(move || (!held.load(Ordering::SeqCst)).then_some(Lost::Voice)),
        ..unmoved()
    };
    let agent = endpoint(&server, Some(KEY)).await;
    let mut device = began(world.live_reading(agent, reading)).await;
    device.say(json!({"type": "listen"})).await;
    there.store(false, Ordering::SeqCst);
    let gone = std::time::Instant::now();
    let frames = until(&mut device, "dropped").await;
    assert_eq!(frames.last().unwrap()["code"], "voice_agent_not_found");
    assert!(gone.elapsed().as_secs() < 5, "{:?}", gone.elapsed());
    device.ended("dropped").await;
}

#[tokio::test]
async fn a_connection_lost_in_the_middle_of_an_answer_is_named() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = begin(&world, &server).await;
    device.say(json!({"type": "listen"})).await;
    say(&device, ENDLESS).await;
    until(&mut device, "sound").await;
    server.cut();
    let frames = until(&mut device, "dropped").await;
    assert_eq!(frames.last().unwrap()["code"], "voice_dropped");
    device.ended("dropped").await;
}

#[tokio::test]
async fn an_older_app_still_gets_one_window_at_a_time() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    let mut device = world.talk_with(agent, "ann", Limits::default(), true);
    assert_eq!(device.json().await.get("live"), None);
    device.say(json!({"type": "listen"})).await;
    say(&device, WORDS).await;
    let frames = until(&mut device, "answer").await;
    assert_eq!(of(&frames, "speech"), NONE);
    let pieces = of(&frames, "heard");
    assert!(
        pieces
            .iter()
            .all(|frame| frame.get("turn").is_none() && frame["text"] != "")
    );
    let before = sound_sent(&server);
    say(&device, WORDS).await;
    device.say(json!({"type": "mute"})).await;
    assert_eq!(rest(&mut device).await, Vec::<Value>::new());
    assert_eq!(sound_sent(&server), before);
}
