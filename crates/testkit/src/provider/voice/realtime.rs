use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use wordperch_core::utf16;

use super::super::declaration::CONVERSATION;
use super::super::modality::{A, Kind, Kit, ModalityProvider, ReaderChoice, Subject, Supported, Unsupported, refused};
use super::super::{BoxFuture, Failure, Modality, SecretWatch};
use super::{Heard, RealtimeVoiceProvider, VoiceEvent, VoiceRequest, VoiceSession};
use crate::expected::Expected;

pub const WORDS: &str = "Why did Mara leave the key with Jory?";
static TURN: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new("^[A-Za-z0-9._:-]{1,64}$").ok());

pub trait VoiceSubject: Subject {
    fn provider(&self) -> &dyn RealtimeVoiceProvider;
    fn passage(&self) -> &str;
    fn speech(&self, words: &str, finished: bool) -> Vec<u8>;
    fn live(&self) -> usize;
}

#[derive(Debug)]
pub struct RealtimeVoice;

fn voice_request(subject: &dyn VoiceSubject, max_cost: Option<i64>) -> Result<VoiceRequest, Failure> {
    let choice = ReaderChoice::new(Modality::Voice, "talk").map_err(refused)?;
    VoiceRequest::new(A, subject.passage(), choice, max_cost).map_err(refused)
}

async fn open(
    subject: &dyn VoiceSubject,
    request: VoiceRequest,
) -> Result<(Box<dyn VoiceSession>, Arc<Heard>), Failure> {
    let (heard, events) = Heard::new();
    let session = subject.provider().open(request, events).await?;
    Ok((session, heard))
}

async fn ended(session: Box<dyn VoiceSession>, heard: &Heard) -> Supported {
    let receipt = session.end().await;
    Supported {
        said: heard.all().iter().flat_map(VoiceEvent::texts).collect(),
        receipt,
    }
}

impl Kind for RealtimeVoice {
    type Subject = dyn VoiceSubject;
    const TASK: &'static str = CONVERSATION;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        Box::pin(async move {
            let (session, heard) = open(subject, voice_request(subject, max_cost)?).await?;
            session.audio(&subject.speech(WORDS, true)).await;
            heard.wait_for(0, VoiceEvent::answered).await;
            Ok(ended(session, &heard).await)
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let refused = |change: fn(&mut VoiceRequest)| -> BoxFuture<'a, Result<(), Failure>> {
            let request = voice_request(subject, None).map(|mut request| {
                change(&mut request);
                request
            });
            Box::pin(async move { subject.provider().open(request?, Arc::new(drop)).await.map(drop) })
        };
        vec![
            ("a language it doesn't speak", refused(|r| r.language = "zz".into())),
            (
                "a model it doesn't serve",
                refused(|r| r.model = Some("unknown/model-0".into())),
            ),
            (
                "an action it doesn't declare",
                refused(|r| r.actions = vec!["summon".into()]),
            ),
        ]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        vec![subject.passage().to_owned(), WORDS.to_owned()]
    }
}

fn saw(watch: &SecretWatch, supported: &Supported) {
    watch.saw(&supported.receipt);
    supported.said.iter().for_each(|s| watch.saw_text(s));
}

fn heard_turns(events: &[VoiceEvent]) -> Vec<(&str, &str, bool)> {
    let heard = events.iter().filter_map(|e| match e {
        VoiceEvent::Heard { text, finished, turn } => Some((text.as_str(), turn.as_str(), *finished)),
        VoiceEvent::Answer { .. } | VoiceEvent::Audio(_) | VoiceEvent::Proposed(_) | VoiceEvent::Ended(_) => None,
    });
    heard.collect()
}

pub async fn a_finished_turn_is_heard_whole_then_answered_in_words_and_sound(
    kit: &mut Kit<RealtimeVoice>,
) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None).expected("valid")?)
        .await
        .expected("open")?;
    session.audio(&subject.speech(WORDS, true)).await;
    let events = heard.wait_for(0, VoiceEvent::answered).await;
    let turn = heard_turns(&events);
    let whole: Vec<_> = turn.iter().filter(|(_, _, finished)| *finished).collect();
    assert_eq!(whole.len(), 1, "one whole line");
    let Some(&&(line, name, _)) = whole.first() else {
        anyhow::bail!("one whole line")
    };
    assert_eq!(WORDS, utf16::trim(line), "the final piece carries the whole line");
    assert!(
        turn.iter().all(|(_, t, _)| *t == name),
        "a turn's pieces share its name"
    );
    let at_whole = events
        .iter()
        .position(|e| matches!(e, VoiceEvent::Heard { finished: true, .. }));
    assert!(
        at_whole < events.iter().position(VoiceEvent::answered),
        "heard before answered"
    );
    let answers: Vec<_> = events.iter().filter(|e| e.answered()).collect();
    assert!(matches!(answers.as_slice(), [VoiceEvent::Answer { text, .. }] if !utf16::is_blank(text)));
    let audio: Vec<_> = events
        .iter()
        .filter_map(|e| {
            if let VoiceEvent::Audio(pcm) = e {
                Some(pcm)
            } else {
                None
            }
        })
        .collect();
    assert!(
        !audio.is_empty() && audio.iter().all(|p| !p.is_empty() && p.len() % 2 == 0),
        "whole 16-bit samples"
    );
    let settled = heard.settle(0).await;
    assert!(
        !settled.iter().any(|e| matches!(e, VoiceEvent::Proposed(_))),
        "no action when none is offered"
    );
    saw(kit.watch(), &ended(session, &heard).await);
    Ok(())
}

pub async fn an_unfinished_turn_is_never_answered(kit: &mut Kit<RealtimeVoice>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None).expected("valid")?)
        .await
        .expected("open")?;
    session.audio(&subject.speech(WORDS, false)).await;
    let events = heard.settle(0).await;
    let answered = |e: &VoiceEvent| {
        matches!(
            e,
            VoiceEvent::Heard { finished: true, .. } | VoiceEvent::Answer { .. } | VoiceEvent::Proposed(_)
        )
    };
    assert!(
        !events.iter().any(answered),
        "a turn the reader hasn't finished gets no answer"
    );
    saw(kit.watch(), &ended(session, &heard).await);
    Ok(())
}

pub async fn a_typed_line_is_answered_like_speech_and_each_turn_has_its_own_name(
    kit: &mut Kit<RealtimeVoice>,
) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None).expected("valid")?)
        .await
        .expected("open")?;
    session.text(WORDS).await;
    heard.wait_for(0, VoiceEvent::answered).await;
    let first = heard.len();
    session.audio(&subject.speech(WORDS, true)).await;
    heard.wait_for(first, VoiceEvent::answered).await;
    let all = heard.all();
    let turns: Vec<&str> = heard_turns(&all).into_iter().filter(|t| t.2).map(|t| t.1).collect();
    assert_eq!(2, turns.len());
    assert_eq!(
        2,
        turns.iter().collect::<BTreeSet<_>>().len(),
        "each turn has its own name"
    );
    for turn in turns {
        assert!(
            TURN.as_ref().is_some_and(|pattern| pattern.is_match(turn)),
            "a turn's name is short and carries no text"
        );
    }
    saw(kit.watch(), &ended(session, &heard).await);
    Ok(())
}

pub async fn ending_closes_the_upstream_once_and_nothing_arrives_after(
    kit: &mut Kit<RealtimeVoice>,
) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None).expected("valid")?)
        .await
        .expected("open")?;
    assert_eq!(1, subject.live(), "one conversation is open");
    session.audio(&subject.speech(WORDS, true)).await;
    heard.wait_for(0, VoiceEvent::answered).await;
    let receipt = session.end().await;
    session.end().await;
    let events = heard.wait_for(0, |e| matches!(e, VoiceEvent::Ended(_))).await;
    let ends: Vec<_> = events.iter().filter(|e| matches!(e, VoiceEvent::Ended(_))).collect();
    assert_eq!(ends.len(), 1, "ended once");
    assert!(
        matches!(ends.first(), Some(VoiceEvent::Ended(None))),
        "an end the reader asked for is no failure"
    );
    let after = heard.len();
    session.audio(&subject.speech(WORDS, true)).await;
    assert_eq!(after, heard.settle(0).await.len(), "nothing arrives after the end");
    assert!(
        matches!(heard.all().last(), Some(VoiceEvent::Ended(_))),
        "the end is last"
    );
    assert_eq!(0, subject.live(), "the upstream is closed");
    let said = heard.all().iter().flat_map(VoiceEvent::texts).collect();
    saw(kit.watch(), &Supported { receipt, said });
    Ok(())
}
