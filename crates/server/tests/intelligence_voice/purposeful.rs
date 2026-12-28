use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_harness_api::{Input, Output};
use wordperch_intelligence::voice::session::Limits;
use wordperch_intelligence_api::voice::purpose::Purpose;
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::Abilities;

use crate::actions::{Script, library, reading, script};
use crate::agents::endpoint;
use crate::live::{of, say};
use crate::sessions::until;
use crate::world::{Device, World, world};

const SECOND: usize = 48_000;

fn voice(first: bool) -> Script {
    script(Abilities {
        actions: vec!["continue".into()],
        typed: first,
        opens: first,
        interrupts: true,
        ..Abilities::default()
    })
}

fn patient(quiet: i64) -> Limits {
    Limits {
        quiet,
        ..Limits::default()
    }
}

async fn start(world: &World, script: &Script, purpose: Purpose, quiet: i64) -> Device {
    let agent = std::sync::Arc::clone(&script.voice);
    let mut device = world.purposeful(agent, purpose, (patient(quiet), reading(40)));
    let connected = device.json().await;
    let first = script.voice.abilities().opens;
    assert_eq!(
        (&connected["purpose"], &connected["speaksFirst"]),
        (&json!(purpose.code()), &json!(first)),
        "{connected}"
    );
    device.say(json!({"type": "listen"})).await;
    device
}

impl Script {
    async fn told(&mut self) -> String {
        loop {
            let said = tokio::time::timeout(Duration::from_secs(10), self.said.recv()).await;
            if let Input::Text(text) = said.unwrap().unwrap() {
                return text;
            }
        }
    }

    fn typed(&mut self) -> Vec<String> {
        let said = std::iter::from_fn(|| self.said.try_recv().ok());
        said.filter_map(|said| if let Input::Text(text) = said { Some(text) } else { None })
            .collect()
    }

    fn answers(&self, answer: u32, text: &str) {
        let pcm = vec![0; SECOND / 10];
        self.agent.send(Output::Audio { answer, pcm }).unwrap();
        let text = text.to_owned();
        self.agent
            .send(Output::Answer {
                answer,
                text,
                last: true,
            })
            .unwrap();
    }

    fn hears(&self, turn: u32, text: &str) {
        let text = text.to_owned();
        self.agent.send(Output::Heard { turn, text, last: true }).unwrap();
    }
}

fn over(frames: &[Value]) -> (&Value, Option<&Value>) {
    let ended = frames.last().unwrap();
    (&ended["reason"], ended.get("place"))
}

#[tokio::test]
async fn silence_after_the_closing_question_ends_it_and_nothing_plays() {
    let world = world().await;
    let mut script = voice(true);
    let mut device = start(&world, &script, Purpose::CatchUp, 1).await;
    assert!(script.told().await.starts_with("The reader tapped “Catch me up”."));
    script.answers(1, "Jory keeps the key. Ready to go on?");
    let frames = until(&mut device, "ended").await;
    assert_eq!(over(&frames), (&json!("finished"), None));
    assert_eq!(of(&frames, "action"), [&Value::Null; 0]);
    assert!(script.typed().is_empty(), "it isn't asked twice");
}

#[tokio::test]
async fn a_voice_that_forgot_to_ask_offers_once_and_then_the_call_ends() {
    let world = world().await;
    let mut script = voice(true);
    let mut device = start(&world, &script, Purpose::CatchUp, 1).await;
    script.told().await;
    script.answers(1, "Jory keeps the key.");
    let offer = script.told().await;
    assert!(offer.contains("offer to go on reading"), "{offer}");
    script.hears(1, &offer);
    script.answers(2, "We can go on when you like.");
    let frames = until(&mut device, "ended").await;
    assert_eq!(over(&frames), (&json!("finished"), None));
    assert!(
        of(&frames, "heard").is_empty(),
        "a line of ours is no caption: {frames:?}"
    );
    assert!(script.typed().is_empty(), "never twice");
}

#[tokio::test]
async fn a_voice_that_can_only_propose_goes_on_reading_after_a_yes() {
    let world = world().await;
    let mut script = voice(true);
    let mut device = start(&world, &script, Purpose::Remember, 10).await;
    assert!(script.told().await.contains("Ask them now what they remember"));
    script.answers(1, "What do you remember?");
    script.hears(1, "Jory has the key.");
    script.answers(2, "That's right. Ready to go on?");
    script.hears(2, "Yes, please.");
    let action = "continue".to_owned();
    script.agent.send(Output::Proposed { action, turn: 2 }).unwrap();
    let frames = until(&mut device, "ended").await;
    let place = json!({"href": "c2.xhtml", "offset": 40});
    assert_eq!(over(&frames), (&json!("reading"), Some(&place)));
}

#[tokio::test]
async fn a_yes_to_a_note_saves_it_and_only_the_next_yes_goes_on_reading() {
    let world = library().await;
    let mut script = script(Abilities {
        actions: vec!["continue".into(), "note".into()],
        typed: true,
        opens: true,
        interrupts: true,
        ..Abilities::default()
    });
    let mut device = start(&world, &script, Purpose::CatchUp, 10).await;
    script.told().await;
    let proposes = |action: &str, turn| {
        let action = action.to_owned();
        script.agent.send(Output::Proposed { action, turn }).unwrap();
    };
    script.hears(1, "Please note that Mara lied.");
    proposes("note", 1);
    until(&mut device, "question").await;
    script.hears(2, "Yes.");
    proposes("continue", 2);
    let saved = until(&mut device, "outcome").await.pop().unwrap();
    assert_eq!((&saved["action"], &saved["state"]), (&json!("note"), &json!("saved")));
    script.answers(3, "It's noted. Ready to go on?");
    until(&mut device, "answer").await;
    script.hears(3, "Yes.");
    proposes("continue", 3);
    let frames = until(&mut device, "ended").await;
    assert_eq!(over(&frames).0, "reading");
    assert!(frames.iter().any(|frame| frame["turn"] == 3), "{frames:?}");
}

#[tokio::test]
async fn after_a_question_the_voice_is_told_what_was_heard_and_goes_on() {
    let world = world().await;
    let mut script = voice(true);
    let mut device = start(&world, &script, Purpose::CatchUp, 10).await;
    script.told().await;
    script.answers(1, "Jory keeps the key, and Mara waits by the lamp.");
    until(&mut device, "answer").await;
    script.hears(1, "Who is Jory?");
    until(&mut device, "heard").await;
    device.say(json!({"type": "played", "answer": 1, "at": 19})).await;
    let noticed = loop {
        let said = tokio::time::timeout(Duration::from_secs(10), script.said.recv()).await;
        if let Input::Noticed(text) = said.unwrap().unwrap() {
            break text;
        }
    };
    assert!(
        noticed.contains("“Jory keeps the key,”") && !noticed.contains("Mara"),
        "{noticed}"
    );
    script.answers(2, "The keeper. And Mara still waits by the lamp. Ready to go on?");
    let answer = until(&mut device, "answer").await.pop().unwrap();
    assert_eq!(answer["answer"], 2);
    device.say(json!({"type": "end"})).await;
    until(&mut device, "ended").await;
}

#[tokio::test]
async fn a_voice_that_cannot_begin_waits_for_the_reader() {
    let world = world().await;
    let mut script = voice(false);
    let mut device = start(&world, &script, Purpose::CatchUp, 1).await;
    let early = tokio::time::timeout(Duration::from_millis(2_500), device.json()).await;
    assert!(early.is_err(), "it neither speaks nor ends: {early:?}");
    script.hears(1, "Catch me up");
    script.answers(1, "Jory keeps the key. Ready to go on?");
    let frames = until(&mut device, "ended").await;
    assert_eq!(of(&frames, "heard")[0]["text"], "Catch me up");
    assert_eq!(over(&frames), (&json!("finished"), None));
    assert!(script.typed().is_empty(), "nothing is ever typed to it");
}

#[tokio::test]
async fn the_owners_voice_service_speaks_first_and_soon() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    assert!(agent.abilities().opens);
    let began = Instant::now();
    let mut device = world.purposeful(agent, Purpose::CatchUp, (patient(10), reading(40)));
    assert_eq!(device.json().await["speaksFirst"], true);
    let connected = began.elapsed();
    let frames = until(&mut device, "sound").await;
    let sounded = began.elapsed();
    assert!(of(&frames, "heard").is_empty(), "{frames:?}");
    println!("connected after {connected:?}, first sound after {sounded:?}");
    assert!(
        sounded.saturating_sub(connected) < Duration::from_secs(1),
        "{sounded:?}"
    );
    until(&mut device, "answer").await;
    device.say(json!({"type": "listen"})).await;
    say(&device, "Who keeps the key?").await;
    let answered = until(&mut device, "answer").await;
    assert_eq!(of(&answered, "heard").last().unwrap()["text"], "Who keeps the key?");
}
