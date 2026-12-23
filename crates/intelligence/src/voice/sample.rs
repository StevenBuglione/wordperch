use std::time::Duration;

use wordperch_harness_api::{Conversation, Failure, Input, Outcome, Output, Problem};
use wordperch_intelligence_api::voice::session::Unheard;
use wordperch_store::Error;
use wordperch_voice_api::Talking;

use crate::gate;

pub type Sample = wordperch_intelligence_api::voice::session::Sample<wordperch_store::Sqlite, crate::Intelligence>;

const PATIENCE: Duration = Duration::from_secs(40);
const TRAILING: Duration = Duration::from_millis(700);
const MOST: usize = 24_000 * 2 * 15;
const INSTRUCTIONS: &str = "You are WordPerch's reading companion. The reader is choosing a voice. Say the sentence \
you are given and nothing else.";
const CONTEXT: &str = "There is no book here. This is a voice sample.";
const LINE: &str = "Hello. Pick a passage, and we can talk about it together.";

fn asked(language: &str) -> String {
    if language.is_empty() {
        format!("Say: {LINE}")
    } else {
        format!("Say this in the language with the tag {language}: {LINE}")
    }
}

pub async fn sample<C: crate::Config>(sample: Sample, tell: impl FnOnce(Result<Vec<u8>, Unheard>) + Send) {
    let mut talking = match opened::<C>(&sample).await {
        Ok(talking) => talking,
        Err(unheard) => return tell(Err(unheard)),
    };
    talking.say(Input::Text(asked(&sample.language))).await;
    let late = || Failure::new(Problem::OutcomeUnknown, "did not answer in time");
    let spoken = tokio::time::timeout(PATIENCE, spoken(talking.as_mut())).await;
    tell(spoken.unwrap_or_else(|_| Err(late())).map_err(Unheard::Failed));
    talking.close().await;
}

async fn opened<C: crate::Config>(sample: &Sample) -> Result<Box<dyn Talking>, Unheard> {
    let limits = sample
        .tasks
        .store()
        .read(|db| gate::within_limits::<C>(db, &sample.reader, wordperch_store::now()));
    limits.map_err(|error| match error {
        Error::Failure(code) => Unheard::Limit(code),
        Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => {
            Unheard::Failed(Failure::new(Problem::Unavailable, "could not be checked"))
        }
    })?;
    let talk = Conversation {
        instructions: INSTRUCTIONS.to_owned(),
        context: CONTEXT.to_owned(),
        language: sample.language.clone(),
        voice: sample.voice.clone(),
        ..Conversation::default()
    };
    let opened = sample.agent.open(&sample.reader, talk, None).await;
    opened.map_err(Unheard::Failed)
}

async fn spoken(talking: &mut dyn Talking) -> Result<Vec<u8>, Failure> {
    let mut sound = Vec::new();
    let mut answered = false;
    while sound.len() < MOST {
        let next = if answered {
            match tokio::time::timeout(TRAILING, talking.heard()).await {
                Ok(next) => next,
                Err(_) => break,
            }
        } else {
            talking.heard().await
        };
        match next {
            Some(Output::Audio { pcm, .. }) => sound.extend_from_slice(&pcm),
            Some(Output::Answer { last: true, .. }) => answered = true,
            Some(Output::Ended(Outcome::Failed(failure))) => return Err(failure),
            Some(Output::Ended(Outcome::Finished(_))) | None => break,
            Some(
                Output::Answer { .. }
                | Output::Write(_)
                | Output::CloseInput
                | Output::Started(_)
                | Output::Reference(_)
                | Output::Reasoning { .. }
                | Output::Heard { .. }
                | Output::Proposed { .. }
                | Output::Called { .. }
                | Output::Work { .. }
                | Output::UsedTool(_)
                | Output::Usage(_)
                | Output::Account(_)
                | Output::Models(_)
                | Output::Question(_),
            ) => {}
        }
    }
    sound.truncate(MOST);
    if sound.is_empty() {
        return Err(Failure::new(Problem::Failed, "answered without speaking"));
    }
    Ok(sound)
}
