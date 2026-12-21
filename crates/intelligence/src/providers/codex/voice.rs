use std::time::Duration;

use tokio::sync::mpsc;
use wordperch_harness_api::{Conversation, Input, Output};

use super::{CodexProvider, Step, arguments, failure, told};
use crate::harness::Talk;
use crate::providers::{Failure, Problem};

const REPLY: Duration = Duration::from_secs(30);

pub const PROMPT: &str = "You are WordPerch's reading companion, talking with the reader about the passage they chose. \
Answer from that passage only, briefly and in the reader's language. If the passage doesn't say, say so. Never take \
actions, hand off, or claim to have done anything. No greeting or follow-up question unless asked.";

pub struct VoiceSession {
    talk: Talk,
    step: Step,
}

impl std::fmt::Debug for VoiceSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VoiceSession")
    }
}

impl VoiceSession {
    pub async fn audio(&self, pcm: Vec<u8>) {
        self.talk.say(Input::Audio(pcm)).await;
    }

    pub async fn text(&self, question: String) {
        self.talk.say(Input::Text(question)).await;
    }

    pub async fn interrupt(&self) {
        self.talk.say(Input::Interrupt).await;
    }

    pub async fn close(self) {
        self.talk.close().await;
        finish(self.step).await;
    }
}

async fn finish(step: Step) {
    if let Some(process) = &step.process {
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
    ) -> Result<(VoiceSession, mpsc::Receiver<Output>), Failure> {
        self.voice_within(reader, title, passage, REPLY).await
    }

    pub async fn voice_within(
        &self,
        reader: &str,
        title: &str,
        passage: &str,
        reply: Duration,
    ) -> Result<(VoiceSession, mpsc::Receiver<Output>), Failure> {
        let harness = self.0.harness().await.map_err(|refused| failure(&refused))?;
        let arguments = arguments(harness.spec.conversation.as_ref(), None).map_err(|refused| failure(&refused))?;
        let step = self.step(reader, &arguments).await?;
        let Some(program) = step.running() else {
            finish(step).await;
            return Err(Failure::with(Problem::Failed, "Codex did not start"));
        };
        let talk = Conversation {
            instructions: PROMPT.to_owned(),
            context: format!("The reader is reading {title}. The passage on their screen:\n\n{passage}"),
            ..Conversation::default()
        };
        match Talk::open(&harness, program, talk, reply).await {
            Ok((talk, told)) => Ok((VoiceSession { talk, step }, told)),
            Err(refused) => {
                let refused = told(&refused);
                step.refused(&refused).await;
                finish(step).await;
                Err(failure(&refused))
            }
        }
    }

    pub async fn signed_out(&self, reader: &str) {
        self.0.vault.needs_relink(reader).await;
    }
}
