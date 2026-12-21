use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};
use wordperch_plugins::harness::{Input, Translator};

use crate::corpus::{self, Frame, Part};
use crate::stats::{resident, row, show};
use crate::talker::{Kind, Talker};

const KINDS: [Kind; 2] = [Kind::Native, Kind::Wasm];

pub(crate) async fn starts(wasm: &Translator) -> Result<()> {
    let begins = Instant::now();
    drop(Talker::started(Kind::Wasm, wasm).await?);
    println!("first Wasm session, opened and started: {}", show(begins.elapsed()));
    for kind in KINDS {
        let mut times = Vec::new();
        for _ in 0..1_000 {
            let begins = Instant::now();
            let talker = Talker::open(kind, wasm).await?;
            times.push(begins.elapsed());
            drop(talker);
        }
        row(&format!("warm open, {kind:?}"), times);
    }
    Ok(())
}

pub(crate) async fn parity(wasm: &Translator) -> Result<()> {
    let mut native = Talker::started(Kind::Native, wasm).await?;
    let mut guest = Talker::started(Kind::Wasm, wasm).await?;
    let mut compared = 0;
    for (_, input) in corpus::conversation(20, 60).into_iter().flatten() {
        let (left, right) = (native.handle(&input).await?, guest.handle(&input).await?);
        ensure!(
            left.canonical() == right.canonical(),
            "native and Wasm disagree: {left:?} {right:?}"
        );
        compared += 1;
    }
    println!("same replies from native and Wasm for {compared} messages");
    Ok(())
}

pub(crate) async fn messages(wasm: &Translator, milliseconds: usize) -> Result<()> {
    let frames = corpus::conversation(milliseconds, 120);
    for kind in KINDS {
        let mut talker = Talker::started(kind, wasm).await?;
        let mut times: Vec<(Part, Duration)> = Vec::new();
        for (part, input) in frames.iter().flatten() {
            let begins = Instant::now();
            let said = talker.handle(input).await?;
            times.push((*part, begins.elapsed()));
            std::hint::black_box(said);
        }
        let name = format!("{milliseconds} ms frames, {kind:?}");
        row(
            &format!("{name}, every message"),
            times.iter().map(|(_, time)| *time).collect(),
        );
        for part in [
            Part::Microphone,
            Part::Answer,
            Part::Words,
            Part::Receipt,
            Part::Control,
        ] {
            let some = times.iter().filter(|(p, _)| *p == part).map(|(_, time)| *time);
            row(&format!("{name}, {part:?}"), some.collect());
        }
    }
    Ok(())
}

pub(crate) async fn largest(wasm: &Translator) -> Result<()> {
    let audio = corpus::pcm(16_000, 5);
    let line = Input::Line(corpus::sound(Some("item-0"), &audio));
    let Input::Line(text) = &line else { return Ok(()) };
    let length = text.len();
    for kind in KINDS {
        let mut talker = Talker::started(kind, wasm).await?;
        let mut times = Vec::new();
        for _ in 0..50 {
            let begins = Instant::now();
            let said = talker.handle(&line).await?;
            times.push(begins.elapsed());
            ensure!(said.len() == 1, "the largest line was refused");
        }
        row(&format!("one line of {length} bytes, {kind:?}"), times);
        if let Talker::Wasm(session) = &talker {
            println!(
                "fuel for that line: {}, memory afterwards: {} KiB",
                session.fuel_used(),
                session.memory() >> 10
            );
        }
    }
    Ok(())
}

pub(crate) async fn saturated(wasm: &Arc<Translator>, sessions: u32) -> Result<()> {
    let frames: Arc<[Frame]> = corpus::conversation(20, 120).into();
    let messages = frames.iter().map(Vec::len).sum::<usize>();
    for kind in KINDS {
        for count in [1, sessions] {
            let mut talkers = Vec::new();
            for _ in 0..count {
                talkers.push(Talker::started(kind, wasm).await?);
            }
            let begins = Instant::now();
            let mut running = tokio::task::JoinSet::new();
            for talker in talkers {
                running.spawn(whole(talker, Arc::clone(&frames)));
            }
            while let Some(done) = running.join_next().await {
                done??;
            }
            let time = begins.elapsed();
            let total = f64::from(count) * f64::from(u32::try_from(messages)?);
            println!(
                "flat out, {kind:?}, {count} sessions: {:.0} messages a second",
                total / time.as_secs_f64()
            );
        }
    }
    Ok(())
}

async fn whole(mut talker: Talker, frames: Arc<[Frame]>) -> Result<()> {
    for (_, input) in frames.iter().flatten() {
        std::hint::black_box(talker.handle(input).await?);
    }
    Ok(())
}

pub(crate) async fn memory(wasm: &Translator) -> Result<()> {
    let frames = corpus::conversation(100, 20);
    let mut kept = Vec::with_capacity(2_048);
    for kind in KINDS {
        used(kind, wasm, &frames, 512, &mut kept).await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        let before = resident()?;
        used(kind, wasm, &frames, 512, &mut kept).await?;
        let grown = resident()?.saturating_sub(before);
        let linear = match kept.last() {
            Some(Talker::Wasm(session)) => session.memory() >> 10,
            Some(Talker::Native(_)) | None => 0,
        };
        println!(
            "memory for 512 more sessions, {kind:?}: {grown} KiB resident, {} KiB each, {linear} KiB linear memory each",
            grown / 512
        );
    }
    Ok(())
}

async fn used(kind: Kind, wasm: &Translator, frames: &[Frame], count: u32, kept: &mut Vec<Talker>) -> Result<()> {
    for _ in 0..count {
        let mut talker = Talker::started(kind, wasm).await?;
        for (_, input) in frames.iter().flatten() {
            std::hint::black_box(talker.handle(input).await?);
        }
        kept.push(talker);
    }
    Ok(())
}
