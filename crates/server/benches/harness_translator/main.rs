#![expect(clippy::print_stdout, reason = "the measurements are this command's output")]

mod corpus;
mod direct;
mod paced;
mod pipe;
#[path = "../../../../plugins/fixtures/codex-voice/src/refusal.rs"]
mod refusal;
mod stats;
mod talker;
#[path = "../../../../plugins/fixtures/codex-voice/src/translator.rs"]
mod translator;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use wordperch_plugins::harness::{Bounds, Translator};

use crate::talker::Kind;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const SESSIONS: u32 = 32;

fn main() -> Result<()> {
    let began = Instant::now();
    let codex = include_bytes!("../../../../plugins/fixtures/codex-voice/codex-voice.wasm");
    let lab = include_bytes!("../../../../plugins/fixtures/harness-lab/harness-lab.wasm");
    let many = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let few = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let wasm = many.block_on(async {
        let compiling = Instant::now();
        let wasm = Arc::new(Translator::new(codex, Bounds::default())?);
        println!("engine and compile once: {}", stats::show(compiling.elapsed()));
        direct::starts(&wasm).await?;
        direct::memory(&wasm).await?;
        direct::parity(&wasm).await?;
        for frame in [20, 100, 500] {
            direct::messages(&wasm, frame).await?;
        }
        direct::largest(&wasm).await?;
        direct::saturated(&wasm, SESSIONS).await?;
        anyhow::Ok(wasm)
    })?;

    let lab = Arc::new(Translator::new(lab, Bounds::default())?);
    for (threads, runtime, length) in [("all threads", &many, 8), ("2 threads", &few, 5)] {
        for kind in [Kind::Native, Kind::Wasm] {
            let name = format!("{SESSIONS} live sessions, {threads}");
            runtime.block_on(paced::run(
                &name,
                kind,
                &wasm,
                SESSIONS,
                Duration::from_secs(length),
                None,
            ))?;
        }
    }
    let name = format!("{SESSIONS} live sessions, 2 threads, one looping");
    let beside = Some(&lab);
    few.block_on(paced::run(
        &name,
        Kind::Wasm,
        &wasm,
        SESSIONS,
        Duration::from_secs(5),
        beside,
    ))?;

    many.block_on(async {
        for kind in [Kind::Native, Kind::Wasm, Kind::Wasm, Kind::Native] {
            pipe::run(kind, &wasm, SESSIONS, Duration::from_secs(3)).await?;
        }
        anyhow::Ok(())
    })?;
    println!("whole run: {}", stats::show(began.elapsed()));
    Ok(())
}
