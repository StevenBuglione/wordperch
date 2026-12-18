//! The operator's live voice for one passage (#170, Kotlin `CodexProvider.voice` and `CodexVoiceSession`): App Server
//! in a new volume holding the reader's sign-in, as one Codex step that lasts until [`VoiceSession::close`]. While it
//! is open, Explain and sign-in wait for it, so a refreshed sign-in is never lost. Closing writes any refresh back by
//! #175's rules and removes the volume. A refused sign-in marks the reader's slot.

use std::sync::Arc;
use std::time::Duration;

use super::realtime::{self, Event, EventFn, Realtime};
use super::{CodexProblem, CodexProvider, Step, failure};
use crate::providers::Failure;

/// How long App Server has to answer each call.
const REPLY: Duration = Duration::from_secs(30);

/// One open voice session: the reader's speech and typed questions go in; [`VoiceSession::close`] ends it and frees
/// the reader's step.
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
    /// Appends the reader's speech; a chunk of a size App Server doesn't take is refused. Whether it was taken.
    pub async fn audio(&self, pcm: &[u8]) -> bool {
        self.realtime.audio(pcm).await
    }

    pub async fn text(&self, question: &str) {
        self.realtime.text(question).await;
    }

    /// Stops the realtime session, then ends the step: App Server's input closed, the container given 10 seconds,
    /// any refreshed sign-in written back and the volume removed.
    pub async fn close(self) {
        self.realtime.stop().await;
        finish(self.step).await;
    }
}

/// Closes App Server's input, then ends the step as Kotlin's `close()` does.
async fn finish(step: Step) {
    if let Some(process) = step.process() {
        process.close_input().await;
    }
    step.close(false).await;
}

impl CodexProvider {
    /// Opens the operator's live voice for `passage` from `title`. `events` may be called from App Server's reading
    /// task until the session closes.
    pub async fn voice(
        &self,
        reader: &str,
        title: &str,
        passage: &str,
        events: EventFn,
    ) -> Result<VoiceSession, Failure> {
        self.voice_within(reader, title, passage, events, REPLY).await
    }

    /// [`CodexProvider::voice`], with each App Server call given `reply`.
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
                let (vault, who) = (vault.clone(), who.clone());
                tokio::spawn(async move { vault.needs_relink(&who).await });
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
