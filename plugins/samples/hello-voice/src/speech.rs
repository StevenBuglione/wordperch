use serde::{Deserialize, Serialize};
use wordperch_plugin::service::{self, Incoming};
use wordperch_plugin::{Audio, Reading, SpeechFailure, SpeechRequest, Voice};

pub(crate) const MODEL: &str = "tts-1";
pub(crate) const SPEECH: &str = "v1/audio/speech";
pub(crate) const VOICES: &str = "v1/audio/voices";
const LONGEST_LIST: usize = 1024 * 1024;
const LONGEST_REFUSAL: usize = 64 * 1024;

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

pub(crate) struct Spoken {
    audio: Audio,
    incoming: Incoming,
}

impl Reading for Spoken {
    fn audio(&self) -> Audio {
        self.audio
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        Ok(self.incoming.read()?)
    }
}

fn named(id: &str) -> Voice {
    Voice {
        id: id.to_owned(),
        name: id.to_owned(),
        language: None,
    }
}

fn refusal(incoming: &mut Incoming) -> Option<SpeechFailure> {
    let answer = incoming.answer();
    let general = SpeechFailure::from_status(answer.status, answer.retry_after)?;
    let refusal: Refusal = incoming.json(LONGEST_REFUSAL).unwrap_or_default();
    Some(match refusal.error.code.as_deref() {
        Some("insufficient_quota") => SpeechFailure::OutOfCredit,
        Some("voice_not_found" | "invalid_voice") => SpeechFailure::UnknownVoice,
        Some("content_policy_violation") => SpeechFailure::TextRefused,
        _ if general == SpeechFailure::Failed(String::new()) => {
            SpeechFailure::Failed(format!("The speech service answered with status {}.", answer.status))
        }
        _ => general,
    })
}

fn audio(content_type: Option<&str>) -> Option<Audio> {
    let kind = content_type?.split(';').next()?.trim().to_ascii_lowercase();
    match kind.as_str() {
        "audio/mpeg" | "audio/mp3" => Some(Audio::Mp3),
        "audio/wav" | "audio/x-wav" => Some(Audio::Wav),
        "audio/ogg" | "audio/opus" => Some(Audio::Ogg),
        "audio/aac" => Some(Audio::Aac),
        "audio/flac" => Some(Audio::Flac),
        _ => None,
    }
}

pub(crate) fn voices(entered: Option<&str>) -> Result<Vec<Voice>, SpeechFailure> {
    let mut incoming = service::get(VOICES)?;
    if matches!(incoming.answer().status, 404 | 405) {
        let names = entered.unwrap_or_default().split(',').map(str::trim);
        return Ok(names.filter(|name| !name.is_empty()).map(named).collect());
    }
    if let Some(failure) = refusal(&mut incoming) {
        return Err(failure);
    }
    let listed: Listed = incoming.json(LONGEST_LIST)?;
    Ok(listed
        .voices
        .into_iter()
        .map(|voice| match voice {
            Named::Id(id) => named(&id),
            Named::Full { id, name, language } => Voice {
                name: name.unwrap_or_else(|| id.clone()),
                id,
                language,
            },
        })
        .collect())
}

pub(crate) fn speak(model: &str, request: &SpeechRequest) -> Result<Spoken, SpeechFailure> {
    played(asked(SPEECH, model, request)?)
}

pub(crate) fn asked(path: &str, model: &str, request: &SpeechRequest) -> Result<Incoming, SpeechFailure> {
    let mut incoming = service::post_json(
        path,
        &Ask {
            model,
            input: &request.text,
            voice: &request.voice,
            response_format: "mp3",
            speed: f64::from(request.speed_percent) / 100.0,
        },
    )?;
    match refusal(&mut incoming) {
        Some(failure) => Err(failure),
        None => Ok(incoming),
    }
}

pub(crate) fn played(incoming: Incoming) -> Result<Spoken, SpeechFailure> {
    let kind = incoming.answer().content_type;
    let audio = audio(kind.as_deref())
        .ok_or_else(|| SpeechFailure::Failed("The speech service's answer isn't audio.".to_owned()))?;
    Ok(Spoken { audio, incoming })
}
