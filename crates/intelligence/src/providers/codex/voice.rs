use std::sync::Arc;
use std::time::Duration;

use super::realtime::{self, Event, EventFn, Realtime};
use super::{CodexProblem, CodexProvider, Step, Vault, failure};
use crate::providers::Failure;

const REPLY: Duration = Duration::from_secs(30);

pub struct VoiceSession {
    realtime: Realtime,
    step: Step,
}

impl std::fmt::Debug for VoiceSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VoiceSession")
    }
}

impl VoiceSession {
    pub async fn audio(&self, pcm: &[u8]) -> bool {
        self.realtime.audio(pcm).await
    }

    pub async fn text(&self, question: &str) {
        self.realtime.text(question).await;
    }

    pub async fn close(self) {
        self.realtime.stop().await;
        finish(self.step).await;
    }
}

async fn finish(step: Step) {
    if let Some(process) = step.process() {
        process.close_input().await;
    }
    step.close(false).await;
}

impl CodexProvider {
    pub async fn voice(
        &self,
        reader: &str,
        title: &str,
        passage: &str,
        events: EventFn,
    ) -> Result<VoiceSession, Failure> {
        self.voice_within(reader, title, passage, events, REPLY).await
    }

    pub async fn voice_within(
        &self,
        reader: &str,
        title: &str,
        passage: &str,
        events: EventFn,
        reply: Duration,
    ) -> Result<VoiceSession, Failure> {
        let step = self.step(reader, &realtime::arguments()).await?;
        let Some(process) = step.process().cloned() else {
            finish(step).await;
            return Err(Failure::with(
                crate::providers::Problem::Failed,
                "App Server did not start",
            ));
        };
        let vault = self.0.vault.clone();
        let who = reader.to_owned();
        let watched: EventFn = Arc::new(move |event: Event| {
            if matches!(event, Event::Failed(CodexProblem::SignedOut, _)) {
                relink(vault.clone(), who.clone());
            }
            events(event);
        });
        let realtime = Realtime::new(process, watched, reply);
        match realtime.open(title, passage).await {
            Ok(()) => Ok(VoiceSession { realtime, step }),
            Err(problem) => {
                step.refused(&problem).await;
                finish(step).await;
                Err(failure(&problem))
            }
        }
    }
}

fn relink(vault: Vault, who: String) {
    tokio::spawn(async move { vault.needs_relink(&who).await });
}
