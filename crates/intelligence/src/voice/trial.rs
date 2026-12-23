use std::time::{Duration, Instant};

use wordperch_harness_api::{Conversation, Failure, Input, Outcome, Output, Problem};
use wordperch_intelligence_api::voice::session::Trial;
use wordperch_voice_api::{Talking, VoiceAgent};

const PATIENCE: Duration = Duration::from_secs(30);
const QUESTION: &str = "Where did Mara leave the key? Answer in one short sentence.";
const PASSAGE: &str = "Mara left the key beside the river.";
const MOST: usize = 500;

pub async fn trial(agent: &dyn VoiceAgent, ask: bool) -> Result<Trial, Failure> {
    let talk = Conversation {
        instructions: super::instructions(&[], false, "en"),
        context: super::context("a sample book", PASSAGE),
        language: "en".to_owned(),
        voice: agent.abilities().voice(None),
        ..Conversation::default()
    };
    let mut talking = agent.open("", talk, None).await?;
    let started = Instant::now();
    let mut found = Trial {
        answer: String::new(),
        spoken: false,
        millis: 0,
    };
    let result = if ask && agent.abilities().typed {
        talking.say(Input::Text(QUESTION.to_owned())).await;
        let late = Err(Failure::new(Problem::OutcomeUnknown, "did not answer in time"));
        let answered = answered(talking.as_mut(), &mut found);
        tokio::time::timeout(PATIENCE, answered).await.unwrap_or(late)
    } else {
        Ok(())
    };
    found.millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    talking.close().await;
    result.map(|()| found)
}

async fn answered(talking: &mut dyn Talking, found: &mut Trial) -> Result<(), Failure> {
    loop {
        match talking.heard().await {
            Some(Output::Audio { .. }) => found.spoken = true,
            Some(Output::Answer { text, last: true, .. }) => {
                found.answer = text.chars().take(MOST).collect();
                return Ok(());
            }
            Some(Output::Ended(Outcome::Failed(failure))) => return Err(failure),
            Some(Output::Ended(Outcome::Finished(_))) | None => {
                return Err(Failure::new(Problem::Failed, "ended before it answered"));
            }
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
}
