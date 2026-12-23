use std::sync::LazyLock;
use std::time::Duration;

use rusqlite::Connection;
use wordperch_harness_api::{self as harness, Conversation, Input, Outcome, Output, Values};
use wordperch_voice_api::{Abilities, About, Codes, Obstacle, Opened, Payer, Pending, Refusal, Talking, VoiceAgent};

use super::run::{arguments, told};
use super::webrtc::{PendingWebRtc, WebRtcSession};
use super::{CodexProvider, PROVIDER, Step, failure};
use crate::harness::Talk;
use crate::providers::accounts::CODEX_NOT_FOR_YOU;
use crate::providers::{AccountProvider as _, AccountStatus, Failure, Problem};
use crate::settings;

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
    kept: Some("OpenAI follows your ChatGPT account's data settings".to_owned()),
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
    provider: CodexProvider,
    reader: String,
    signed_out: bool,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodexTalk")
    }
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

pub fn refusal(db: &Connection, reader: &str) -> wordperch_store::Result<Option<Refusal>> {
    let refused = |obstacle, code, words: &str| {
        Some(Refusal {
            obstacle,
            code,
            words: words.to_owned(),
        })
    };
    if settings::codex_operator(db)?.as_deref() != Some(reader) {
        return Ok(refused(Obstacle::NotForYou, "codex_operator_only", CODEX_NOT_FOR_YOU));
    }
    if settings::codex_voice(db)?.as_deref() != Some(reader) {
        return Ok(refused(Obstacle::Off, "codex_voice_off", OFF));
    }
    Ok(None)
}

impl CodexProvider {
    pub async fn voice(&self) -> CodexVoice {
        let voices = self.0.harness().await.map(|harness| harness.spec.voices.clone());
        CodexVoice {
            provider: self.clone(),
            abilities: Abilities {
                typed: true,
                interrupts: true,
                voices: voices.unwrap_or_default(),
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

    async fn connect_webrtc(
        &self,
        pending: PendingWebRtc,
        opened: &Talk,
        actions: Vec<String>,
    ) -> Result<WebRtcSession, Failure> {
        let Some(answer) = opened.reply().map(str::to_owned) else {
            tracing::warn!("codex voice opened without webrtc answer");
            return Err(Failure::with(Problem::Failed, "Codex returned no voice answer"));
        };
        pending.connect(&answer, actions, self.reply).await.map_err(|refused| {
            tracing::warn!(problem = ?refused.problem, detail = ?refused.detail, "codex webrtc connect failed");
            failure(&told(&refused))
        })
    }

    async fn begin(&self, reader: &str, mut talk: Conversation) -> Result<Live, Failure> {
        let inner = &self.provider.0;
        let harness = inner.harness().await.map_err(|refused| failure(&refused))?;
        let picked = talk.voice.as_deref();
        let voice = picked.filter(|id| harness.spec.voices.iter().any(|voice| voice.id == *id));
        let values = Values {
            voice,
            ..Values::default()
        };
        let arguments = arguments(harness.spec.conversation.as_ref(), values).map_err(|refused| failure(&refused))?;
        let pending = self.prepare_webrtc(&mut talk).await?;
        let actions = talk.actions.clone();
        let step = self.provider.step(reader, &arguments).await?;
        let Some(program) = step.running() else {
            finish(step).await;
            return Err(Failure::with(Problem::Failed, "Codex did not start"));
        };
        let opened = match Talk::open(&harness, program, talk, self.reply).await {
            Ok(opened) => opened,
            Err(refused) => {
                tracing::warn!(problem = ?refused.problem, detail = ?refused.detail, "codex voice failed to open");
                let refused = told(&refused);
                step.refused(&refused).await;
                finish(step).await;
                return Err(failure(&refused));
            }
        };
        let webrtc = match pending {
            Some(pending) => match self.connect_webrtc(pending, &opened, actions).await {
                Ok(session) => Some(session),
                Err(error) => {
                    opened.close().await;
                    finish(step).await;
                    return Err(error);
                }
            },
            None => None,
        };
        Ok(Live {
            talk: opened,
            webrtc,
            step,
            provider: self.provider.clone(),
            reader: reader.to_owned(),
            signed_out: false,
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

    fn open<'a>(&'a self, reader: &'a str, talk: Conversation) -> Pending<'a, Opened> {
        Box::pin(async move {
            let live = self.begin(reader, talk).await.map_err(shared)?;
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
                other @ (Input::Line(_) | Input::Exited(_)) => self.talk.say(other).await,
            }
        })
    }

    fn heard(&mut self) -> Pending<'_, Option<Output>> {
        Box::pin(self.next_output())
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
    fn note_signed_out(&mut self, output: Option<&Output>) {
        if let Some(Output::Ended(Outcome::Failed(failure))) = output {
            self.signed_out |= failure.problem == harness::Problem::SignedOut;
        }
    }

    async fn next_output(&mut self) -> Option<Output> {
        let Some(webrtc) = &mut self.webrtc else {
            let output = self.talk.heard().await;
            self.note_signed_out(output.as_ref());
            return output;
        };
        loop {
            let next = tokio::select! {
                output = webrtc.heard() => Either::Media(output),
                output = self.talk.heard() => Either::Control(output),
            };
            match next {
                Either::Media(output)
                | Either::Control(output @ (Some(Output::Ended(_) | Output::Proposed { .. }) | None)) => {
                    self.note_signed_out(output.as_ref());
                    return output;
                }
                Either::Control(Some(_)) => {}
            }
        }
    }
}
