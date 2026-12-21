use serde::{Deserialize, Serialize};
use wordperch_net::service::{Entered, Incoming, Request as Sent, Service, ServiceError};
use wordperch_speech_api::{Audio, Failure, MOST_TEXT, Pending, Reading, Request, Service as Chosen, Speaker, Voice};

pub const MODEL: &str = "tts-1";
const SPEECH: &str = "v1/audio/speech";
const VOICES: &str = "v1/audio/voices";
const LONGEST_LIST: usize = 1024 * 1024;
const LONGEST_REFUSAL: usize = 64 * 1024;
const MOST_VOICES: usize = 500;

#[derive(Debug, Clone)]
pub struct Endpoint {
    service: Service,
    model: String,
    voices: Vec<String>,
}

#[derive(Serialize)]
struct Ask<'a> {
    model: &'a str,
    input: &'a str,
    voice: &'a str,
    response_format: &'static str,
    speed: f64,
}

#[derive(Deserialize)]
struct Listed {
    voices: Vec<Named>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Named {
    Id(String),
    Full {
        id: String,
        name: Option<String>,
        language: Option<String>,
    },
}

#[derive(Default, Deserialize)]
struct Refusal {
    #[serde(default)]
    error: Problem,
}

#[derive(Default, Deserialize)]
struct Problem {
    #[serde(default)]
    code: Option<String>,
}

#[derive(Debug)]
struct Spoken {
    audio: Audio,
    incoming: Incoming,
    ended: bool,
}

fn told(error: ServiceError) -> Failure {
    match error {
        ServiceError::KeyRejected => Failure::KeyRejected,
        ServiceError::Failed(_) | ServiceError::Timeout => Failure::Unavailable,
        ServiceError::Refused(reason) => Failure::Failed(reason),
    }
}

fn named(id: &str) -> Voice {
    Voice {
        id: id.to_owned(),
        name: id.to_owned(),
        language: None,
    }
}

impl From<Named> for Voice {
    fn from(voice: Named) -> Self {
        match voice {
            Named::Id(id) => named(&id),
            Named::Full { id, name, language } => Self {
                name: name.unwrap_or_else(|| id.clone()),
                id,
                language,
            },
        }
    }
}

async fn accepted(incoming: Incoming) -> Result<Incoming, Failure> {
    let (status, retry_after) = (incoming.status(), incoming.retry_after());
    if (200..300).contains(&status) {
        return Ok(incoming);
    }
    let body = incoming.text(LONGEST_REFUSAL).await.unwrap_or_default();
    let refusal: Refusal = serde_json::from_str(&body).unwrap_or_default();
    Err(match (refusal.error.code.as_deref(), status) {
        (Some("insufficient_quota"), _) | (_, 402) => Failure::OutOfCredit,
        (Some("voice_not_found" | "invalid_voice"), _) => Failure::UnknownVoice,
        (Some("content_policy_violation"), _) => Failure::TextRefused,
        (_, 401 | 403) => Failure::KeyRejected,
        (_, 429) => Failure::Busy(retry_after),
        (_, 500..=599) => Failure::Unavailable,
        _ => Failure::Failed(format!("The speech service answered with status {status}.")),
    })
}

impl Endpoint {
    pub fn new(chosen: &Chosen, key: Option<&str>) -> Result<Self, String> {
        let service = Service::new(&Entered {
            address: &chosen.address,
            key,
            ca: chosen.certificate.as_deref(),
            ..Entered::default()
        })
        .map_err(|error| error.to_string())?;
        let model = chosen.model.trim();
        Ok(Self {
            service,
            model: if model.is_empty() { MODEL } else { model }.to_owned(),
            voices: chosen.voices.clone(),
        })
    }

    pub fn host(&self) -> String {
        self.service.host()
    }

    async fn listed(&self) -> Result<Vec<Voice>, Failure> {
        let asked = self
            .service
            .send(Sent {
                method: "GET",
                path: VOICES,
                ..Sent::default()
            })
            .await
            .map_err(told)?;
        if matches!(asked.status(), 404 | 405) {
            return Ok(self.voices.iter().map(|id| named(id)).collect());
        }
        let body = accepted(asked).await?.text(LONGEST_LIST).await.map_err(told)?;
        let listed: Listed = serde_json::from_str(&body)
            .map_err(|_| Failure::Failed("The speech service's list of voices can't be read.".to_owned()))?;
        Ok(listed.voices.into_iter().take(MOST_VOICES).map(Voice::from).collect())
    }

    async fn read(&self, request: Request) -> Result<Spoken, Failure> {
        if request.text.trim().is_empty() || request.text.chars().count() > MOST_TEXT {
            return Err(Failure::TextRefused);
        }
        let body = serde_json::to_vec(&Ask {
            model: &self.model,
            input: &request.text,
            voice: &request.voice,
            response_format: "mp3",
            speed: f64::from(request.speed_percent) / 100.0,
        })
        .map_err(|_| Failure::TextRefused)?;
        let asked = self
            .service
            .send(Sent {
                method: "POST",
                path: SPEECH,
                content_type: Some("application/json"),
                body,
            })
            .await
            .map_err(told)?;
        let incoming = accepted(asked).await?;
        let audio = incoming
            .content_type()
            .and_then(Audio::from_mime)
            .ok_or_else(|| Failure::Failed("The speech service's answer isn't audio.".to_owned()))?;
        Ok(Spoken {
            audio,
            incoming,
            ended: false,
        })
    }
}

impl Speaker for Endpoint {
    fn voices(&self) -> Pending<'_, Vec<Voice>> {
        Box::pin(self.listed())
    }

    fn speak(&self, request: Request) -> Pending<'_, Box<dyn Reading>> {
        Box::pin(async move {
            let reading: Box<dyn Reading> = Box::new(self.read(request).await?);
            Ok(reading)
        })
    }
}

impl Reading for Spoken {
    fn audio(&self) -> Audio {
        self.audio
    }

    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>> {
        Box::pin(async move {
            if self.ended {
                return Ok(None);
            }
            let part = self.incoming.read().await.map_err(told);
            self.ended = !matches!(part, Ok(Some(_)));
            part
        })
    }
}
