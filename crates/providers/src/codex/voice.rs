use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use tokio::sync::watch;
use tokio::time::{Interval, MissedTickBehavior};
use wordperch_core::language::Language;
use wordperch_core::told::Told;
use wordperch_harness_api::{
    self as harness, Conversation, Input, Loaded, OperationKind, Outcome, Output, Values, WorkState,
};
use wordperch_providers_api::turns::Turn;
use wordperch_voice_api::{
    Abilities, About, Behind, Codes, LEFT, Obstacle, Opened, Payer, Pending, Refusal, TURNED_OFF, Talking, VoiceAgent,
};

use super::early::Purpose;
use super::run::{arguments, told};
use super::webrtc::{PendingWebRtc, WebRtcSession};
use super::{CodexFailure, CodexProvider, PROVIDER, Step, failure};
use crate::accounts::codex_not_for_you;
use crate::accounts::offered::connected;
use crate::desk::{Connected, sharing};
use crate::harness::Talk;
use crate::readers::GLANCE;
use crate::settings::Settings;
use crate::{AccountProvider as _, AccountStatus, Failure, Problem};

const REPLY: Duration = Duration::from_secs(30);

pub const OFF: &str = "Talking with ChatGPT is off on this server. The owner can turn it on in Admin, AI and X-Ray.";
pub const SIGNED_OUT: &str = "Connect ChatGPT in Settings, Your AI accounts, then try Talk again.";

static ABOUT: LazyLock<About> = LazyLock::new(|| About {
    id: PROVIDER.to_owned(),
    name: "ChatGPT".to_owned(),
    label: "ChatGPT voice".to_owned(),
    monogram: "CG".to_owned(),
    destination: "OpenAI".to_owned(),
    supplier: Some("OpenAI".to_owned()),
    connects: Some(PROVIDER.to_owned()),
    kept: Some(Told::said(|language| {
        language
            .pick(
                "OpenAI follows your ChatGPT account's data settings",
                "OpenAI sigue los ajustes de datos de tu cuenta de ChatGPT",
            )
            .to_owned()
    })),
    payer: Payer::Reader,
    asks: false,
    route: PROVIDER.to_owned(),
    provider: "account:codex".to_owned(),
    account: Some("your plan".to_owned()),
    sign_in: Some(SIGNED_OUT.to_owned()),
    codes: Codes {
        dropped: "codex_voice_dropped",
        unavailable: "codex_voice_unavailable",
    },
});

#[derive(Debug, Clone)]
pub struct CodexVoice {
    provider: CodexProvider,
    abilities: Abilities,
    reply: Duration,
    in_band: bool,
}

struct Live {
    talk: Talk,
    webrtc: Option<WebRtcSession>,
    step: Step,
    desk: Option<Connected>,
    provider: CodexProvider,
    reader: String,
    signed_out: bool,
    leave: watch::Receiver<u64>,
    glance: Interval,
    over: bool,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodexTalk")
    }
}

fn took(asked: Duration, started: Duration, greeted: Duration, heard: Duration) {
    tracing::info!(
        tools = ?asked,
        container = ?started.saturating_sub(asked),
        program = ?greeted.saturating_sub(started),
        sound = ?heard.saturating_sub(greeted),
        "a call with ChatGPT opened"
    );
}

async fn finish(step: Step) {
    if let Some(process) = &step.process {
        process.close_input().await;
    }
    step.close(false).await;
}

fn shared(failure: Failure) -> harness::Failure {
    let problem = if failure.problem == Problem::SignedOut {
        harness::Problem::SignedOut
    } else if failure.problem == Problem::Account {
        harness::Problem::Account
    } else {
        harness::Problem::Unavailable
    };
    harness::Failure::new(problem, failure.detail.unwrap_or_default())
}

pub fn refusal(settings: Settings, db: &Connection, reader: &str) -> wordperch_store::Result<Option<Refusal>> {
    let refused = |obstacle, code, words: &str| {
        Some(Refusal {
            obstacle,
            code,
            words: words.to_owned(),
        })
    };
    if (settings.codex_operator)(db)?.as_deref() != Some(reader) {
        let words = codex_not_for_you();
        return Ok(refused(
            Obstacle::NotForYou,
            "codex_operator_only",
            words.pick(Language::English),
        ));
    }
    if (settings.codex_voice)(db)?.as_deref() != Some(reader) {
        return Ok(refused(Obstacle::Off, "codex_voice_off", OFF));
    }
    Ok(None)
}

impl CodexProvider {
    pub async fn voice(&self) -> CodexVoice {
        let harness = self.0.harness().await.ok();
        let thinking = harness
            .as_ref()
            .map(|harness| harness.thinking(OperationKind::Conversation));
        let opens = harness.as_ref().is_some_and(|harness| harness.spec.opens);
        let voices = harness.map(|harness| harness.spec.voices.clone());
        CodexVoice {
            provider: self.clone(),
            abilities: Abilities {
                typed: true,
                opens,
                interrupts: true,
                functions: false,
                hands_off: true,
                voices: voices.unwrap_or_default(),
                thinking: thinking.unwrap_or_default(),
                ..Abilities::default()
            },
            reply: REPLY,
            in_band: false,
        }
    }
}

impl CodexVoice {
    #[must_use]
    pub const fn within(mut self, reply: Duration) -> Self {
        self.reply = reply;
        self
    }

    #[must_use]
    pub const fn in_band(mut self) -> Self {
        self.in_band = true;
        self
    }

    async fn prepare_webrtc(&self, talk: &mut Conversation) -> Result<Option<PendingWebRtc>, Failure> {
        if self.in_band {
            return Ok(None);
        }
        let prepared = PendingWebRtc::prepare().await.map_err(|refused| {
            tracing::warn!(problem = ?refused.problem, detail = ?refused.detail, "codex webrtc prepare failed");
            failure(&told(&refused))
        })?;
        talk.offer = Some(prepared.offer().to_owned());
        Ok(Some(prepared))
    }

    async fn connect_webrtc(&self, pending: PendingWebRtc, opened: &Talk) -> Result<WebRtcSession, Failure> {
        let Some(answer) = opened.reply().map(str::to_owned) else {
            tracing::warn!("codex voice opened without webrtc answer");
            return Err(Failure::with(Problem::Failed, "ChatGPT returned no voice answer"));
        };
        pending.connect(&answer, self.reply).await.map_err(|refused| {
            tracing::warn!(problem = ?refused.problem, detail = ?refused.detail, "codex webrtc connect failed");
            failure(&told(&refused))
        })
    }

    async fn tools(&self, reader: &str, behind: Option<Behind>) -> Result<Option<Connected>, Failure> {
        let Some(behind) = behind else { return Ok(None) };
        let turn = Turn {
            reader: reader.to_owned(),
            book: behind.book,
            thread: behind.thread,
            id: behind.id,
            live: Some(behind.tools),
            drawing: None,
            passage: None,
            spoken: true,
            bare: false,
            result_bytes: None,
        };
        let used = sharing(&turn);
        let desk = self.provider.0.hosting.desk.take_turn(PROVIDER, turn, used).await;
        desk.map(Some).map_err(|refused| failure(&CodexFailure::from(refused)))
    }

    async fn greet(&self, harness: &Arc<Loaded>, step: Step, talk: Conversation) -> Result<(Talk, Step), Failure> {
        let Some(program) = step.running() else {
            finish(step).await;
            return Err(Failure::with(Problem::Failed, "ChatGPT did not start"));
        };
        match Talk::open(harness, program, talk, self.reply).await {
            Ok(opened) => Ok((opened, step)),
            Err(refused) => {
                tracing::warn!(problem = ?refused.problem, detail = ?refused.detail, "codex voice failed to open");
                let refused = told(&refused);
                step.refused(&refused).await;
                finish(step).await;
                Err(failure(&refused))
            }
        }
    }

    async fn begin(&self, reader: &str, mut talk: Conversation, behind: Option<Behind>) -> Result<Live, Failure> {
        let began = Instant::now();
        let inner = &self.provider.0;
        let harness = inner.harness().await.map_err(|refused| failure(&refused))?;
        let leave = inner.leaving.watch(reader);
        let desk = self.tools(reader, behind).await?;
        if let Some(desk) = &desk {
            talk.tools = desk.tools.clone();
        }
        let voice = self.abilities.voice(talk.voice.as_deref());
        let values = Values {
            voice: voice.as_deref(),
            model: talk.model.as_deref(),
            tools: desk.as_ref().map(Connected::server),
            ..Values::default()
        };
        let arguments = arguments(harness.spec.conversation.as_ref(), values).map_err(|refused| failure(&refused))?;
        let pending = self.prepare_webrtc(&mut talk).await?;
        let address = desk.as_ref().map(|desk| desk.address.as_str());
        let asked = began.elapsed();
        let step = self.provider.step(reader, &arguments, address).await?;
        let started = began.elapsed();
        let (opened, step) = self.greet(&harness, step, talk).await?;
        let greeted = began.elapsed();
        let webrtc = match pending {
            Some(pending) => match self.connect_webrtc(pending, &opened).await {
                Ok(session) => Some(session),
                Err(error) => {
                    opened.close().await;
                    finish(step).await;
                    return Err(error);
                }
            },
            None => None,
        };
        took(asked, started, greeted, began.elapsed());
        let mut glance = tokio::time::interval(GLANCE);
        glance.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Ok(Live {
            talk: opened,
            webrtc,
            step,
            desk,
            provider: self.provider.clone(),
            reader: reader.to_owned(),
            signed_out: false,
            leave,
            glance,
            over: false,
        })
    }

    async fn obstacle(&self, reader: &str) -> Option<Refusal> {
        let unavailable = || Refusal {
            obstacle: Obstacle::Unavailable,
            code: ABOUT.codes.unavailable,
            words: ABOUT.not_started(),
        };
        match self.provider.0.vault.voice(reader).await {
            Err(_) => return Some(unavailable()),
            Ok(Some(refused)) => return Some(refused),
            Ok(None) => {}
        }
        let connected = self.provider.status(reader).await.ok() == Some(AccountStatus::Connected);
        (!connected).then(|| Refusal {
            obstacle: Obstacle::SignedOut,
            code: "signed_out",
            words: SIGNED_OUT.to_owned(),
        })
    }
}

impl VoiceAgent for CodexVoice {
    fn about(&self) -> &About {
        &ABOUT
    }

    fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    fn refusal<'a>(&'a self, reader: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(self.obstacle(reader))
    }

    fn stand_by(&self, reader: &str) {
        self.provider.0.stand_by(reader, Purpose::Call);
    }

    fn open<'a>(&'a self, reader: &'a str, talk: Conversation, behind: Option<Behind>) -> Pending<'a, Opened> {
        Box::pin(async move {
            let live = self.begin(reader, talk, behind).await.map_err(shared)?;
            let live: Box<dyn Talking> = Box::new(live);
            Ok(live)
        })
    }
}

impl Talking for Live {
    fn say(&mut self, input: Input) -> Pending<'_, ()> {
        Box::pin(async move {
            let Some(webrtc) = &self.webrtc else {
                self.talk.say(input).await;
                return;
            };
            match input {
                Input::Audio(pcm) => webrtc.audio(pcm).await,
                Input::Text(text) => {
                    webrtc.ask().await;
                    self.talk.say(Input::Text(text)).await;
                }
                Input::Interrupt => {
                    webrtc.interrupt().await;
                    self.talk.say(Input::Interrupt).await;
                }
                Input::Stop => {
                    webrtc.stop().await;
                    self.talk.say(Input::Stop).await;
                }
                other @ (Input::Line(_) | Input::Exited(_) | Input::Noticed(_) | Input::Returned { .. }) => {
                    self.talk.say(other).await;
                }
            }
        })
    }

    fn heard(&mut self) -> Pending<'_, Option<Output>> {
        Box::pin(self.next())
    }

    fn waited(&self) -> Option<Duration> {
        self.webrtc.as_ref().map(WebRtcSession::waited)
    }

    fn close(self: Box<Self>) -> Pending<'static, ()> {
        Box::pin(async move {
            if self.signed_out {
                self.provider.0.vault.needs_relink(&self.reader).await;
            }
            if let Some(webrtc) = self.webrtc {
                webrtc.close().await;
            }
            self.talk.close().await;
            finish(self.step).await;
        })
    }
}

enum Either {
    Media(Option<Output>),
    Control(Option<Output>),
}

impl Live {
    fn note(&mut self, output: Option<&Output>) {
        let started = matches!(
            output,
            Some(Output::Work {
                state: WorkState::Started,
                ..
            })
        );
        if let Some(desk) = self.desk.as_ref().filter(|_| started) {
            desk.renew();
        }
        if let Some(Output::Ended(Outcome::Failed(failure))) = output {
            self.signed_out |= failure.problem == harness::Problem::SignedOut;
        }
    }

    fn ends(&mut self, problem: harness::Problem, why: &str) -> Output {
        self.over = true;
        Output::Ended(Outcome::Failed(harness::Failure::new(problem, why)))
    }

    async fn still_allowed(&self) -> bool {
        let inner = &self.provider.0;
        connected(&inner.hosting, PROVIDER) && matches!(inner.vault.voice(&self.reader).await, Ok(None))
    }

    async fn next(&mut self) -> Option<Output> {
        if self.over {
            return None;
        }
        loop {
            tokio::select! {
                output = said(&mut self.talk, self.webrtc.as_mut()) => {
                    self.note(output.as_ref());
                    return output;
                }
                _ = self.leave.changed() => return Some(self.ends(harness::Problem::SignedOut, LEFT)),
                _ = self.glance.tick() => {}
            }
            if !self.still_allowed().await {
                return Some(self.ends(harness::Problem::NotAllowed, TURNED_OFF));
            }
        }
    }
}

async fn said(talk: &mut Talk, webrtc: Option<&mut WebRtcSession>) -> Option<Output> {
    let Some(webrtc) = webrtc else {
        return talk.heard().await;
    };
    loop {
        let next = tokio::select! {
            output = webrtc.heard() => Either::Media(output),
            output = talk.heard() => Either::Control(output),
        };
        match next {
            Either::Media(output)
            | Either::Control(
                output @ (Some(
                    Output::Ended(_)
                    | Output::Work { .. }
                    | Output::Reasoning { .. }
                    | Output::UsedTool(_)
                    | Output::Usage(_),
                )
                | None),
            ) => return output,
            Either::Control(Some(_)) => {}
        }
    }
}
