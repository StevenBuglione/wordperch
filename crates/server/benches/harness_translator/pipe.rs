use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, ensure};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, BufReader};
use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Role, Run};
use wordperch_agents::service::Engines;
use wordperch_intelligence::providers::codex::realtime::{Event, Realtime};
use wordperch_plugins::harness::{Input, Operation, Output, Translator};
use wordperch_testkit::engine::{FakeEngine, Program, Reaction, Transcript};

use crate::corpus;
use crate::stats::row;
use crate::talker::Kind;

const FRAME: Duration = Duration::from_millis(20);
const IMAGE: &str = "wp/codex:stand-in";

struct AppServer {
    sound: String,
}

impl Program for AppServer {
    fn start(&self, _spec: &Value) -> Option<Transcript> {
        let mut transcript = Transcript::new(0);
        transcript.reads = vec![0; 1 << 16];
        Some(transcript)
    }

    fn read(&self, _spec: &Value, line: &[u8]) -> Reaction {
        let packet: Value = serde_json::from_slice(line).unwrap_or_default();
        let id = packet
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|id| u32::try_from(id).ok());
        let answer = |result: Value| {
            let line = id.map_or_default(|id| corpus::reply(id, &result) + "\n");
            Reaction::default().stdout(&line)
        };
        match packet.get("method").and_then(Value::as_str).unwrap_or_default() {
            "initialized" => Reaction::default(),
            "account/read" => answer(json!({"account": {"type": "chatgpt"}})),
            "thread/start" => answer(json!({"thread": {"id": corpus::THREAD}})),
            "thread/realtime/start" => answer(json!({})).stdout(&(corpus::notice("started", json!({})) + "\n")),
            "thread/realtime/appendAudio" => answer(json!({})).stdout(&self.sound),
            _ => answer(json!({})),
        }
    }
}

#[derive(Clone, Default)]
struct Trips {
    waiting: Arc<Mutex<VecDeque<Instant>>>,
    times: Arc<Mutex<Vec<Duration>>>,
}

impl Trips {
    fn sent(&self) {
        lock(&self.waiting).push_back(Instant::now());
    }

    fn heard(&self) {
        if let Some(sent) = lock(&self.waiting).pop_front() {
            lock(&self.times).push(sent.elapsed());
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) async fn run(kind: Kind, wasm: &Arc<Translator>, sessions: u32, length: Duration) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let engine = FakeEngine::start(dir.path())?;
    engine.image(IMAGE, json!({"dev.wordperch.harness": "codex"}));
    let image = format!("sha256:{}", wordperch_plugins::package::sha256(IMAGE.as_bytes()));
    let sound = corpus::sound(Some("item-0"), &corpus::pcm(20, 11)) + "\n";
    engine.program(&image, Arc::new(AppServer { sound }));
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    let runtime = AgentRuntime::new(status, &[7; 32])?;
    let trips = Trips::default();
    let frames = u32::try_from(length.as_millis() / FRAME.as_millis())?;
    let mut running = tokio::task::JoinSet::new();
    for _ in 0..sessions {
        let run = Run::new(Role::Agent, &image, &["app-server"], "codex");
        let process = Arc::new(runtime.start(&run).await?);
        let (wasm, trips) = (Arc::clone(wasm), trips.clone());
        running.spawn(async move {
            let own = Trips {
                waiting: Arc::default(),
                times: Arc::clone(&trips.times),
            };
            let outcome = match kind {
                Kind::Native => today(&process, &own, frames).await,
                Kind::Wasm => plugin(&process, &wasm, &own, frames).await,
            };
            process.destroy().await;
            outcome
        });
    }
    while let Some(done) = running.join_next().await {
        done??;
    }
    let times = std::mem::take(&mut *lock(&trips.times));
    let expected = usize::try_from(frames * sessions)?;
    ensure!(
        times.len() == expected,
        "{} of {expected} frames came back",
        times.len()
    );
    let who = match kind {
        Kind::Native => "today's adapter",
        Kind::Wasm => "Wasm translator",
    };
    row(
        &format!("{sessions} sessions over the stand-in pipe, {who}, round trip"),
        times,
    );
    Ok(())
}

async fn today(process: &Arc<ContainerProcess>, trips: &Trips, frames: u32) -> Result<()> {
    let heard = trips.clone();
    let events = Arc::new(move |event| {
        if matches!(event, Event::Audio(_)) {
            heard.heard();
        }
    });
    let realtime = Realtime::new(Arc::clone(process), events, Duration::from_secs(5));
    let opened = realtime.open("The Lighthouse", "Jory keeps the key.").await;
    ensure!(opened.is_ok(), "today's adapter did not open: {opened:?}");
    let pcm = corpus::pcm(20, 9);
    let mut clock = tokio::time::interval(FRAME);
    for _ in 0..frames {
        clock.tick().await;
        trips.sent();
        realtime.audio(&pcm).await;
    }
    tokio::time::sleep(FRAME * 10).await;
    Ok(())
}

async fn plugin(process: &ContainerProcess, wasm: &Translator, trips: &Trips, frames: u32) -> Result<()> {
    let mut lines = BufReader::new(process.stdout().context("no output")?).lines();
    let (mut session, first) = wasm.open(&Operation::Conversation(corpus::request())).await?;
    let mut started = apply(process, trips, first).await?;
    let microphone = Input::Audio(corpus::pcm(20, 9));
    let mut clock = tokio::time::interval(FRAME);
    let mut left = frames + 10;
    while left > 0 {
        let outputs = tokio::select! {
            line = lines.next_line() => session.handle(&Input::Line(line?.context("the stand-in ended")?)).await?,
            _ = clock.tick(), if started => {
                left -= 1;
                if left < 10 {
                    continue;
                }
                trips.sent();
                session.handle(&microphone).await?
            }
        };
        started |= apply(process, trips, outputs).await?;
    }
    Ok(())
}

async fn apply(process: &ContainerProcess, trips: &Trips, outputs: Vec<Output>) -> Result<bool> {
    let mut started = false;
    for output in outputs {
        if let Output::Write(text) = output {
            process.write(text.as_bytes()).await?;
        } else if let Output::Audio(_) = output {
            trips.heard();
        } else {
            ensure!(matches!(output, Output::Started(_)), "unexpected {output:?}");
            started = true;
        }
    }
    Ok(started)
}
