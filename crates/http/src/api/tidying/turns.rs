use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, broadcast, watch};
use wordperch_intelligence_api::tasks::model::{Event, Origin, Task, TaskKind};
use wordperch_intelligence_api::tasks::problems::NOTES_WAITED;
use wordperch_intelligence_api::tasks::store::{Subscription as _, Tasks as _};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_store::{Error, Result};

use super::super::Api;
use crate::Services;

const LETTING_GO: Duration = Duration::from_secs(2);
const CALLS: usize = 32;

#[derive(Debug)]
pub(in crate::api) struct Turns {
    pub(super) alone: Mutex<()>,
    writing: watch::Sender<Option<String>>,
    calls: broadcast::Sender<String>,
}

impl Default for Turns {
    fn default() -> Self {
        Self {
            alone: Mutex::default(),
            writing: watch::Sender::new(None),
            calls: broadcast::channel(CALLS).0,
        }
    }
}

struct Writing<'a>(&'a Turns);

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        self.0.writing.send_replace(None);
    }
}

pub(in crate::api) async fn step_aside<S: Services>(api: &Api<S>, reader: &str) {
    let mut writing = api.tidying.writing.subscribe();
    if writing.borrow().as_deref() != Some(reader) {
        return;
    }
    drop(api.tidying.calls.send(reader.to_owned()));
    let gone = writing.wait_for(|writing| writing.as_deref() != Some(reader));
    drop(tokio::time::timeout(LETTING_GO, gone).await);
}

fn goes_first(task: &Task) -> bool {
    task.kind != TaskKind::Tidy && task.origin == Origin::Reader && !task.status.ended()
}

async fn asked_something<S: Services>(api: &Api<S>, reader: &str) -> Result<()> {
    let mut events = api.threads()?.tasks().subscribe(reader)?;
    if let Event::Snapshot(running) = events.snapshot()
        && running.iter().any(goes_first)
    {
        return Ok(());
    }
    while let Some(event) = events.next().await {
        if matches!(&event, Event::Changed(task) if goes_first(task)) {
            return Ok(());
        }
    }
    std::future::pending().await
}

async fn called(mut calls: broadcast::Receiver<String>, reader: &str) {
    loop {
        match calls.recv().await {
            Ok(caller) if caller != reader => {}
            Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => return,
            Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
        }
    }
}

pub(super) async fn unless_asked<S: Services, T>(
    api: &Arc<Api<S>>,
    reader: &str,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    let calls = api.tidying.calls.subscribe();
    api.tidying.writing.send_replace(Some(reader.to_owned()));
    let _writing = Writing(&api.tidying);
    tokio::select! {
        done = work => done,
        asked = asked_something(api, reader) => asked.and(Err(Error::Failure(NOTES_WAITED))),
        () = called(calls, reader) => Err(Error::Failure(NOTES_WAITED)),
    }
}
