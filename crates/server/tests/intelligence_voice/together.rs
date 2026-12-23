use serde_json::{Value, json};
use wordperch_intelligence::voice::Incoming;
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::checks::{ENDLESS, WORDS, speech};

use crate::actions::{Session, kept, library, reading};
use crate::agents::endpoint;
use crate::live::{of, rest, say, sound_sent};
use crate::sessions::until;
use crate::world::{Device, World, query, run};

const PLACE: &str = "SELECT href || ':' || utf16_offset || ':' || revision FROM reading_checkpoint";

async fn conversing(world: &World, server: &VoiceServer) -> Device {
    let mut device = world.live_reading(endpoint(server, Some(KEY)).await, reading(14));
    let connected = device.json().await;
    assert_eq!(
        (&connected["live"], connected["actions"].as_array().unwrap().len()),
        (&json!(true), 9)
    );
    device.say(json!({"type": "listen"})).await;
    device
}

fn ran(frames: &[Value]) -> Vec<&Value> {
    let kinds = ["action", "question", "unclear", "outcome"];
    frames
        .iter()
        .filter(|frame| kinds.iter().any(|kind| frame["type"] == *kind))
        .collect()
}

async fn performed(device: &Device, action: &Value, playing: bool) {
    let place = action
        .get("place")
        .cloned()
        .unwrap_or(json!({"href": "c2.xhtml", "offset": 14}));
    device
        .say(
            json!({"type": "performed", "id": action["id"], "done": true, "href": place["href"],
            "offset": place["offset"], "playing": playing}),
        )
        .await;
}

#[tokio::test]
async fn a_command_talked_over_happens_once() {
    let world = library().await;
    let mut talk = Session::live(&world, reading(14)).await;
    let action = talk.asks("Go to chapter one.", "chapter").await;
    talk.starts();
    assert_eq!(talk.device.json().await["type"], "speech");
    talk.again("chapter", 1);
    let outcome = talk.performs(&action, false).await;
    assert_eq!((&outcome["state"], &outcome["id"]), (&json!("done"), &action["id"]));
    talk.heard("Who is Mara?", true).await;
    talk.proposes("chapter");
    assert_eq!(talk.device.json().await["type"], "unclear", "the agent repeats itself");

    assert_eq!(talk.asks("Bookmark this.", "bookmark").await["state"], "saved");
    talk.starts();
    assert_eq!(talk.device.json().await["type"], "speech");
    talk.again("bookmark", 3);
    talk.heard("And who is Jory?", true).await;
    talk.again("bookmark", 3);
    talk.nothing_more().await;
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn a_spoken_yes_over_the_question_saves_one_note() {
    let world = library().await;
    let mut talk = Session::live(&world, reading(14)).await;
    let question = talk.asks("Note that Mara lied.", "note").await;
    assert_eq!(question["type"], "question");
    talk.coughs().await;
    talk.says("Yes.").await;
    let saved = talk.device.json().await;
    assert_eq!((&saved["state"], &saved["id"]), (&json!("saved"), &question["id"]));
    talk.device
        .say(json!({"type": "confirm", "id": question["id"], "yes": true}))
        .await;
    talk.says("Yes.").await;
    talk.nothing_more().await;
    assert_eq!(kept(&world), (1, 0, 1));
}

#[tokio::test]
async fn a_cough_keeps_the_command_and_late_words_start_none() {
    let world = library().await;
    let mut talk = Session::live(&world, reading(14)).await;
    talk.says("Bookmark this.").await;
    talk.coughs().await;
    talk.again("bookmark", 1);
    assert_eq!(talk.device.json().await["state"], "saved");

    talk.starts();
    assert_eq!(talk.device.json().await["type"], "speech");
    talk.starts();
    assert_eq!(talk.device.json().await["type"], "speech");
    talk.late("Undo that.", 3).await;
    talk.again("undo", 3);
    talk.nothing_more().await;
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn a_bookmark_is_made_and_undone_by_voice_with_one_start() {
    let world = library().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = conversing(&world, &server).await;
    say(&device, "Please bookmark this page.").await;
    let frames = until(&mut device, "outcome").await;
    assert_eq!(frames.last().unwrap()["state"], "saved");
    assert_eq!(kept(&world).1, 1);
    say(&device, "Please undo that.").await;
    let frames = until(&mut device, "outcome").await;
    let undone = frames.last().unwrap();
    assert_eq!(
        (&undone["action"], &undone["state"]),
        (&json!("bookmark"), &json!("undone"))
    );
    assert_eq!(kept(&world).1, 0);
    say(&device, "Please undo that.").await;
    let frames = until(&mut device, "outcome").await;
    assert_eq!(frames.last().unwrap()["reason"], "voice_nothing_to_undo");
}

#[tokio::test]
async fn no_command_is_heard_while_muted() {
    let world = library().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = conversing(&world, &server).await;
    device.say(json!({"type": "mute"})).await;
    rest(&mut device).await;
    let before = server.heard().len();
    for words in ["Please bookmark this page.", "Go to chapter one.", "Please continue."] {
        say(&device, words).await;
    }
    assert_eq!(rest(&mut device).await, Vec::<Value>::new());
    assert_eq!((server.heard().len(), kept(&world)), (before, (0, 0, 0)));
    device.say(json!({"type": "listen"})).await;
    say(&device, "Please bookmark this page.").await;
    until(&mut device, "outcome").await;
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn reading_aloud_is_confirmed_after_the_microphone_is_closed() {
    let world = library().await;
    let server = VoiceServer::realtime().await.unwrap();
    for words in ["Please continue.", "Go to chapter one and start reading."] {
        let mut device = conversing(&world, &server).await;
        say(&device, words).await;
        let frames = until(&mut device, "action").await;
        let action = frames.last().unwrap();
        device.say(json!({"type": "mute"})).await;
        device.say(json!({"type": "cancel"})).await;
        performed(&device, action, true).await;
        let frames = until(&mut device, "outcome").await;
        let outcome = frames.last().unwrap();
        assert_eq!(
            (&outcome["state"], &outcome["playing"]),
            (&json!("done"), &json!(true)),
            "{words}"
        );
        rest(&mut device).await;
        let before = sound_sent(&server);
        say(&device, "Please bookmark this page.").await;
        assert_eq!(
            rest(&mut device).await,
            Vec::<Value>::new(),
            "the book is heard by nobody"
        );
        assert_eq!(sound_sent(&server), before);
        device.say(json!({"type": "end"})).await;
        device.ended("ended").await;
    }
    assert_eq!(kept(&world), (0, 0, 0));
}

#[tokio::test]
async fn a_conversation_without_a_command_leaves_the_reading_position_alone() {
    let world = library().await;
    run(
        &world.store,
        "INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision) VALUES('ann', 'e1', 'c2.xhtml', 14, 7);",
    );
    let place = || query(&world.store, |db| db.query_row(PLACE, [], |r| r.get::<_, String>(0)));
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = conversing(&world, &server).await;
    say(&device, WORDS).await;
    let mut frames = until(&mut device, "answer").await;
    say(&device, ENDLESS).await;
    frames.extend(until(&mut device, "sound").await);
    device.to.send(Incoming::Binary(speech(WORDS, true))).await.unwrap();
    frames.extend(until(&mut device, "speech").await);
    frames.extend(until(&mut device, "answer").await);
    assert_eq!(of(&frames, "speech").len(), 3);
    assert_eq!(ran(&frames), Vec::<&Value>::new());
    device.say(json!({"type": "end"})).await;
    let left = rest(&mut device).await;
    assert_eq!(of(&left, "ended")[0]["reason"], "ended");
    assert_eq!((place().as_str(), kept(&world)), ("c2.xhtml:14:7", (0, 0, 0)));
}
