use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use wordperch_harness_api::{Conversation, Problem};
use wordperch_intelligence::Intelligence;
use wordperch_intelligence::voice::session::Limits;
use wordperch_intelligence::voice::{Incoming, Outgoing, trial};
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::checks::{LONG, WORDS, speech};
use wordperch_voice_api::{Connect as _, Service};

use crate::agents::{endpoint, format, host, install};
use crate::hello_talk::TalkServer;
use crate::why::{everyday_turn, why};
use crate::world::{Device, World, base64, world};

async fn talk(world: &World, server: &VoiceServer, limits: Limits) -> Device {
    let mut device = world.talk_with(endpoint(server, Some(KEY)).await, "ann", limits, true);
    assert_eq!(
        device.json().await,
        json!({"type": "connected", "numbered": true, "actions": ["bookmark"]})
    );
    device
}

fn holds(file: &[u8], said: &[u8]) -> bool {
    file.windows(said.len()).any(|part| part == said)
}

pub(crate) async fn until(device: &mut Device, kind: &str) -> Vec<Value> {
    let mut frames = Vec::new();
    loop {
        let frame = match device.next().await {
            Outgoing::Text(text) => serde_json::from_str(&text).unwrap(),
            Outgoing::Binary(pcm) => json!({"type": "sound", "answer": pcm[0]}),
            Outgoing::Close(..) => unreachable!("closed after {frames:?}"),
        };
        let done = frame["type"] == kind && frame["final"] != json!(false);
        frames.push(frame);
        if done {
            return frames;
        }
    }
}

fn files(folder: &Path) -> Vec<Vec<u8>> {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let (folders, plain): (Vec<_>, Vec<_>) = entries.partition(|path| path.is_dir());
    let read = plain
        .iter()
        .filter(|path| path.is_file())
        .map(|path| std::fs::read(path).unwrap());
    read.chain(folders.iter().flat_map(|folder| files(folder))).collect()
}

#[tokio::test]
async fn an_endpoint_talk_numbers_its_answers_and_keeps_only_a_receipt() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = talk(&world, &server, Limits::default()).await;
    device.say(json!({"type": "listen"})).await;
    device.to.send(Incoming::Binary(speech(WORDS, true))).await.unwrap();
    let frames = until(&mut device, "answer").await;
    let named = |kind: &str| frames.iter().filter(|f| f["type"] == kind).count();
    assert_eq!((named("speaking"), named("action")), (1, 0));
    assert!(named("sound") > 0);
    let speaking = frames.iter().position(|f| f["type"] == "speaking");
    assert!(
        speaking < frames.iter().position(|f| f["type"] == "sound"),
        "named before its sound"
    );
    device.say(json!({"type": "end"})).await;
    device.ended("ended").await;
    device.session.await.unwrap();

    let (task, model, state, charge) = world.operation();
    assert_eq!(model, "Home voice", "the service's address isn't its name");
    assert_eq!(
        (task.as_str(), state.as_str(), charge.as_str()),
        ("voice", "completed", "none")
    );
    assert_eq!(world.task(), ("talk".into(), "done".into(), None));
    let sound = speech(WORDS, false);
    let encoded = base64(&sound);
    let said: [&[u8]; 5] = [
        &sound,
        encoded.as_bytes(),
        WORDS.as_bytes(),
        b"In the passage",
        KEY.as_bytes(),
    ];
    let files = files(world.folder());
    assert!(files.iter().any(|file| holds(file, b"voice")), "the receipt is there");
    for said in said {
        let kept = files.iter().any(|file| holds(file, said));
        assert!(!kept, "{} was stored", String::from_utf8_lossy(said));
    }
    assert_eq!(server.asked(), [format!("/v1/realtime Bearer {KEY}")]);
    for _ in 0..100 {
        if server.open() == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the connection stayed open");
}

#[tokio::test]
async fn a_cancelled_answer_is_acknowledged_and_never_heard_again() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = talk(&world, &server, Limits::default()).await;
    device.say(json!({"type": "text", "text": LONG})).await;
    until(&mut device, "sound").await;
    device.say(json!({"type": "cancel"})).await;
    let stopped = until(&mut device, "stopped").await.pop().unwrap();
    assert_eq!(stopped, json!({"type": "stopped", "answer": 1}));
    device.say(json!({"type": "text", "text": WORDS})).await;
    let after = until(&mut device, "answer").await;
    assert!(
        after.iter().all(|frame| frame["answer"] != json!(1)),
        "answer 1 came back: {after:?}"
    );
    assert!(after.iter().any(|frame| frame["type"] == "sound"));
    device.say(json!({"type": "end"})).await;
}

#[tokio::test]
async fn an_action_the_reader_asked_for_reaches_the_app_once() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = talk(&world, &server, Limits::default()).await;
    device.say(json!({"type": "listen"})).await;
    let asked = speech("Please bookmark this page.", true);
    device.to.send(Incoming::Binary(asked)).await.unwrap();
    let frames = until(&mut device, "answer").await;
    let actions: Vec<&Value> = frames.iter().filter(|frame| frame["type"] == "action").collect();
    assert_eq!(actions, [&json!({"type": "action", "action": "bookmark", "turn": 1})]);
}

#[tokio::test]
async fn a_lost_connection_is_named_and_a_time_limit_ends_the_talk() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = talk(&world, &server, Limits::default()).await;
    server.cut();
    let dropped = device.json().await;
    assert_eq!(
        (&dropped["type"], &dropped["code"]),
        (&json!("dropped"), &json!("voice_dropped"))
    );
    assert!(dropped["reason"].as_str().unwrap().contains("Reconnect"));
    device.ended("dropped").await;
    device.session.await.unwrap();
    assert_eq!(world.task().2.as_deref(), Some("voice_dropped"));
    let turn = everyday_turn();
    assert_eq!(
        why(&turn)[..4],
        [
            Some("voice_dropped"),
            Some("connection_closed"),
            Some("session.updated"),
            Some("wordperch-realtime")
        ]
    );

    let limits = Limits {
        max: 1,
        idle: 60,
        listen: 60,
        recheck: 10,
        quiet: 10,
    };
    let mut device = talk(&world, &server, limits).await;
    device.ended("time_limit").await;
}

#[tokio::test]
async fn a_refused_key_or_address_starts_nothing_and_shows_no_secret() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let mut device = world.talk_with(
        endpoint(&server, Some("another-key-0123456789")).await,
        "ann",
        Limits::default(),
        true,
    );
    let denied = device.json().await;
    assert_eq!(
        (&denied["type"], &denied["code"]),
        (&json!("denied"), &json!("voice_unavailable"))
    );
    assert!(!denied.to_string().contains("key-"), "{denied}");
    device.session.await.unwrap();
    let turn = everyday_turn();
    assert_eq!(turn["gen_ai.operation.name"], "talk");
    assert_eq!(why(&turn)[..3], [Some("voice_unavailable"), Some("key_refused"), None]);
    server.refuses(Some(500));
    let failure = endpoint(&server, None)
        .await
        .open("ann", Conversation::default(), None)
        .await
        .unwrap_err();
    assert_eq!(failure.problem, Problem::Unavailable);
    assert!(!format!("{failure:?}").contains(KEY), "{failure:?}");
    for address in [
        "ws://93.184.216.34/v1",
        "ftp://192.0.2.10/v1",
        "http://user:pass@127.0.0.1/v1",
    ] {
        let service = Service {
            address: address.into(),
            ..Service::default()
        };
        assert!(
            Intelligence::connect(&service, None, &format().await).is_err(),
            "{address}"
        );
    }
}

#[tokio::test]
async fn a_trial_asks_a_made_up_question() {
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    let tried = trial(agent.as_ref(), true).await.unwrap();
    assert!(tried.answer.contains("Mara left the key") && tried.spoken, "{tried:?}");
    server.refuses(Some(401));
    let refused = trial(agent.as_ref(), false).await.unwrap_err();
    assert_eq!(refused.problem, Problem::Account);
}

#[tokio::test]
async fn one_provider_offers_several_agents_and_each_talk_reaches_the_one_picked() {
    let world = world().await;
    let make = || {
        let service: Box<dyn wordperch_voice_api::checks::Service + Send> = Box::new(TalkServer::default());
        service
    };
    let server = VoiceServer::start("/talk", None, Arc::new(make)).await.unwrap();
    let host = host(&world.store, world.folder());
    install(&host, &server).await;
    let agents: Vec<_> = host.voices().into_iter().map(Intelligence::plugged).collect();
    let told: Vec<_> = agents
        .iter()
        .map(|agent| (agent.about().name.as_str(), agent.about().supplier.as_deref()))
        .collect();
    assert_eq!(told, [("Hello Guide", Some("Hello")), ("Hello Tutor", Some("Hello"))]);
    for agent in agents {
        let mut device = world.talk_with(Arc::clone(&agent), "ann", Limits::default(), true);
        assert_eq!(device.json().await["type"], "connected");
    }
    let asked = server.asked();
    assert!(
        asked[0].starts_with("/talk?agent=guide") && asked[1].starts_with("/talk?agent=tutor"),
        "{asked:?}"
    );
}

#[tokio::test]
async fn turning_a_plugin_off_ends_its_talk() {
    let world = world().await;
    let make = || {
        let service: Box<dyn wordperch_voice_api::checks::Service + Send> = Box::new(TalkServer::default());
        service
    };
    let server = VoiceServer::start("/talk", None, Arc::new(make)).await.unwrap();
    let host = host(&world.store, world.folder());
    install(&host, &server).await;
    let agent = Intelligence::plugged(host.voices().pop().unwrap());
    assert_eq!(agent.abilities().actions, Vec::<String>::new());
    let mut device = world.talk_with(Arc::clone(&agent), "ann", Limits::default(), true);
    assert_eq!(device.json().await["type"], "connected");
    host.set_enabled(crate::agents::SAMPLE, false).await.unwrap();
    assert_eq!(device.json().await["code"], "voice_dropped");
    assert!(host.voices().is_empty());
    assert!(
        agent.open("ann", Conversation::default(), None).await.is_err(),
        "an old handle is no way in"
    );

    host.set_enabled(crate::agents::SAMPLE, true).await.unwrap();
    let ids: Vec<String> = host.voices().into_iter().map(|voice| voice.id).collect();
    assert_eq!(ids, ["hello-talk:guide", "hello-talk:tutor"]);
    wordperch_plugins::reviewed::set_developer(&world.store, false).unwrap();
    assert!(
        host.voices().is_empty(),
        "an unreviewed plugin needs the developer setting"
    );
}
