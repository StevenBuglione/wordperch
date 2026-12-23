use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_intelligence::voice::Outgoing;
use wordperch_intelligence::voice::session::Limits;
use wordperch_testkit::engine::{Program, Reaction, Transcript};
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::VoiceAgent;
use wordperch_voice_api::checks::Service;

use crate::agents::endpoint;
use crate::world::{THREAD, World, base64, note, reply, world};

const PIECES: usize = 400;
const QUIET: Duration = Duration::from_millis(250);

struct Talker {
    named: bool,
}

impl Talker {
    fn answer(&self, packet: &Value, out: Reaction) -> Reaction {
        let id = packet["id"].as_i64().unwrap_or(0);
        let about = |kind: &str, field: &str, value: Value| {
            let mut params = json!({"threadId": THREAD});
            params[field] = value;
            note(kind, &params)
        };
        match packet["method"].as_str() {
            Some("account/read") => out.stdout(&reply(id, &json!({"account": {"type": "chatgpt"}}))),
            Some("thread/start") => out.stdout(&reply(id, &json!({"thread": {"id": THREAD}}))),
            Some("thread/realtime/start") => out
                .stdout(&reply(id, &json!({})))
                .stdout(&note("started", &json!({"threadId": THREAD}))),
            Some("thread/realtime/appendText") => {
                let which: u8 = packet["params"]["text"].as_str().unwrap().parse().unwrap();
                let item = self.named.then(|| format!("item-{which}"));
                let sound =
                    json!({"data": base64(&[which; 960]), "sampleRate": 24_000, "numChannels": 1, "itemId": item});
                let piece = about("outputAudio/delta", "audio", sound);
                let done = json!({"threadId": THREAD, "role": "assistant", "text": format!("answer {which}")});
                let out = (0..PIECES).fold(out.stdout(&reply(id, &json!({}))), |out, _| out.stdout(&piece));
                out.stdout(&note("transcript/done", &done))
            }
            Some("thread/realtime/stop") => {
                out.stdout(&reply(id, &json!({})))
                    .stdout(&about("closed", "reason", Value::Null))
            }
            _ => out.stdout(&reply(id, &json!({}))),
        }
    }
}

impl Program for Talker {
    fn start(&self, _spec: &Value) -> Option<Transcript> {
        Some((0..32).fold(Transcript::new(0), |held, _| held.input()).held())
    }

    fn read(&self, _spec: &Value, bytes: &[u8]) -> Reaction {
        let text = String::from_utf8_lossy(bytes);
        let packets = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or(Value::Null));
        packets.fold(Reaction::default(), |out, packet| self.answer(&packet, out))
    }
}

#[derive(Default)]
struct Flood;

impl Service for Flood {
    fn hears(&mut self, message: &Value) -> Vec<Value> {
        let Some(which) = message.pointer("/item/content/0/text").and_then(Value::as_str) else {
            let ready = message["type"] == "session.update";
            return ready.then(|| json!({"type": "session.updated"})).into_iter().collect();
        };
        let sound = base64(&[which.parse().unwrap(); 960]);
        let id = format!("resp-{which}");
        let mut out = vec![json!({"type": "response.created", "response": {"id": id}})];
        for _ in 0..PIECES {
            out.push(json!({"type": "response.output_audio.delta", "response_id": id, "delta": sound}));
        }
        out.push(json!({"type": "response.done", "response": {"id": id, "status": "completed"}}));
        out
    }
}

async fn quiet(device: &mut crate::world::Device, mut each: impl FnMut(&[u8])) {
    while let Ok(Some(frame)) = tokio::time::timeout(QUIET, device.from.recv()).await {
        if let Outgoing::Binary(pcm) = frame {
            each(&pcm);
        }
    }
}

async fn interruption(world: &World, agent: Arc<dyn VoiceAgent>) -> (Duration, usize, usize) {
    let mut device = world.talk_with(agent, "ann", Limits::default(), true);
    assert_eq!(device.json().await["type"], "connected");
    device.say(json!({"type": "text", "text": "1"})).await;
    for _ in 0..50 {
        device.next().await;
    }
    let at = Instant::now();
    device.say(json!({"type": "cancel"})).await;
    let (mut last, mut after, mut late) = (at, 0, 0);
    quiet(&mut device, |_| {
        last = Instant::now();
        after += 1;
    })
    .await;
    device.say(json!({"type": "text", "text": "2"})).await;
    for _ in 0..50 {
        device.next().await;
    }
    device.say(json!({"type": "cancel"})).await;
    loop {
        if let Outgoing::Text(text) = device.next().await
            && text.contains("\"stopped\"")
        {
            break;
        }
    }
    device.say(json!({"type": "text", "text": "3"})).await;
    quiet(&mut device, |pcm| late += usize::from(pcm[0] == 2)).await;
    device.say(json!({"type": "end"})).await;
    (last.duration_since(at), after, late)
}

async fn measured(name: &str, runs: usize, make: impl AsyncFn() -> (Duration, usize, usize)) {
    let mut found = Vec::new();
    for _ in 0..runs {
        found.push(make().await);
    }
    found.sort();
    let after: Vec<usize> = found.iter().map(|run| run.1).collect();
    let late: Vec<usize> = found.iter().map(|run| run.2).collect();
    eprintln!(
        "{name}: last sound after cancel median {:?}, longest {:?}; pieces after {after:?}; after stopped {late:?}",
        found[runs / 2].0,
        found[runs - 1].0
    );
    assert_eq!(late.iter().sum::<usize>(), 0, "{name}: a stopped answer came back");
    let promptly = Duration::from_millis(500);
    assert!(found[runs / 2].0 < promptly, "{name}: {:?}", found[runs / 2].0);
}

fn runs() -> usize {
    std::env::var("WORDPERCH_VOICE_RUNS")
        .ok()
        .and_then(|runs| runs.parse().ok())
        .unwrap_or(1)
}

async fn program(named: bool) -> (Duration, usize, usize) {
    let world = world().await;
    world.link().await;
    world.engine.program(&world.image, Arc::new(Talker { named }));
    let agent = Arc::new(world.provider.voice().await.in_band());
    interruption(&world, agent).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_program_voice_stops_promptly_and_stays_stopped() {
    measured("program, named answers", runs(), async || program(true).await).await;
    measured("program, unnamed answers", runs(), async || program(false).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_endpoint_voice_stops_promptly_and_stays_stopped() {
    measured("endpoint", runs(), async || {
        let world = world().await;
        let make = || {
            let service: Box<dyn Service + Send> = Box::new(Flood);
            service
        };
        let greeting = json!({"type": "session.created", "session": {"type": "realtime", "audio": {}}});
        let server = VoiceServer::start("/v1/realtime", Some(greeting), Arc::new(make))
            .await
            .unwrap();
        let agent = endpoint(&server, Some(KEY)).await;
        interruption(&world, agent).await
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a timing measurement, not a check"]
async fn how_long_wordperch_adds_between_a_question_and_the_first_sound() {
    let mut took: Vec<Duration> = Vec::new();
    for _ in 0..runs().max(9) {
        let world = world().await;
        world.link().await;
        world.engine.program(&world.image, Arc::new(Talker { named: true }));
        let mut device = world.talk_with(
            Arc::new(world.provider.voice().await.in_band()),
            "ann",
            Limits::default(),
            true,
        );
        assert_eq!(device.json().await["type"], "connected");
        let asked = Instant::now();
        device.say(json!({"type": "text", "text": "1"})).await;
        while !matches!(device.next().await, Outgoing::Binary(_)) {}
        took.push(asked.elapsed());
        device.say(json!({"type": "end"})).await;
        device.session.await.unwrap();
    }
    took.sort();
    eprintln!(
        "TIMED a question, to the first sound of an answer that takes no time: median {:?}, slowest {:?}",
        took[took.len() / 2],
        took[took.len() - 1]
    );
}
