use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};
use tokio::time::MissedTickBehavior;
use wordperch_plugins::harness::{Fault, Input, Operation, Translator};

use crate::corpus::{self, Frame};
use crate::stats::{processor, row};
use crate::talker::{Kind, Talker};

const FRAME: Duration = Duration::from_millis(20);

#[derive(Default)]
struct Times {
    messages: Vec<Duration>,
    frames: Vec<Duration>,
}

pub(crate) async fn run(
    name: &str,
    kind: Kind,
    wasm: &Arc<Translator>,
    sessions: u32,
    length: Duration,
    lab: Option<&Arc<Translator>>,
) -> Result<()> {
    let frames: Arc<[Frame]> = corpus::conversation(20, usize::try_from(length.as_secs())?).into();
    let done = Arc::new(AtomicBool::new(false));
    let looping = lab.map(|lab| tokio::spawn(misbehave(Arc::clone(lab), Arc::clone(&done))));
    let used = processor()?;
    let mut running = tokio::task::JoinSet::new();
    for number in 0..sessions {
        let talker = Talker::started(kind, wasm).await?;
        running.spawn(live(talker, Arc::clone(&frames), FRAME * number / sessions));
    }
    let mut all = Times::default();
    while let Some(times) = running.join_next().await {
        let times = times??;
        all.messages.extend(times.messages);
        all.frames.extend(times.frames);
    }
    done.store(true, Ordering::Relaxed);
    let used = processor()?.saturating_sub(used);
    let late = all.frames.iter().filter(|time| **time > FRAME).count();
    let total = all.frames.len();
    row(&format!("{name}, {kind:?}, a message"), all.messages);
    row(&format!("{name}, {kind:?}, tick to frame done"), all.frames);
    println!(
        "    frames done after the next was due: {late} of {total}; processor time {:.2} s in {} s",
        used.as_secs_f64(),
        length.as_secs()
    );
    if let Some(looping) = looping {
        println!("    looping sessions ended meanwhile: {}", looping.await??);
    }
    Ok(())
}

async fn live(mut talker: Talker, frames: Arc<[Frame]>, offset: Duration) -> Result<Times> {
    let mut times = Times::default();
    let mut clock = tokio::time::interval_at(tokio::time::Instant::now() + offset, FRAME);
    clock.set_missed_tick_behavior(MissedTickBehavior::Burst);
    for frame in frames.iter() {
        let due = clock.tick().await;
        for (_, input) in frame {
            let begins = Instant::now();
            std::hint::black_box(talker.handle(input).await?);
            times.messages.push(begins.elapsed());
        }
        times.frames.push(due.elapsed());
    }
    Ok(times)
}

async fn misbehave(lab: Arc<Translator>, done: Arc<AtomicBool>) -> Result<u32> {
    let mut ended = 0;
    while !done.load(Ordering::Relaxed) {
        let (mut session, _) = lab.open(&Operation::Conversation(corpus::request())).await?;
        let outcome = session.handle(&Input::Text("loop".into())).await;
        ensure!(matches!(outcome, Err(Fault::TooSlow)), "the loop was not stopped");
        ended += 1;
    }
    Ok(ended)
}
