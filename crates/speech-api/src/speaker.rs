use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;

pub const MOST_TEXT: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audio {
    Mp3,
    Wav,
    Ogg,
    Aac,
    Flac,
}

impl Audio {
    pub const fn mime(self) -> &'static str {
        match self {
            Self::Mp3 => "audio/mpeg",
            Self::Wav => "audio/wav",
            Self::Ogg => "audio/ogg",
            Self::Aac => "audio/aac",
            Self::Flac => "audio/flac",
        }
    }

    pub fn from_mime(mime: &str) -> Option<Self> {
        let kind = mime.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        match kind.as_str() {
            "audio/mpeg" | "audio/mp3" => Some(Self::Mp3),
            "audio/wav" | "audio/x-wav" | "audio/wave" => Some(Self::Wav),
            "audio/ogg" | "audio/opus" => Some(Self::Ogg),
            "audio/aac" => Some(Self::Aac),
            "audio/flac" => Some(Self::Flac),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub text: String,
    pub voice: String,
    pub language: Option<String>,
    pub speed_percent: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    pub start: u32,
    pub end: u32,
    pub from_ms: u32,
    pub to_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("the service refused the key")]
    KeyRejected,
    #[error("the service has no such voice")]
    UnknownVoice,
    #[error("the service won't read this text")]
    TextRefused,
    #[error("the service is busy")]
    Busy(Option<u32>),
    #[error("the service's account has no credit left")]
    OutOfCredit,
    #[error("the service can't be reached")]
    Unavailable,
    #[error("{0}")]
    Failed(String),
}

impl Failure {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::KeyRejected => "speech_key_rejected",
            Self::UnknownVoice => "speech_unknown_voice",
            Self::TextRefused => "speech_text_refused",
            Self::Busy(_) => "speech_busy",
            Self::OutOfCredit => "speech_out_of_credit",
            Self::Unavailable => "speech_unavailable",
            Self::Failed(_) => "speech_failed",
        }
    }
}

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, Failure>> + Send + 'a>>;

pub trait Reading: Send + Debug {
    fn audio(&self) -> Audio;
    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>>;
    fn word_times(&self) -> bool {
        false
    }
    fn words(&mut self) -> Vec<Word> {
        Vec::new()
    }
}

pub trait Speaker: Send + Sync + Debug {
    fn voices(&self) -> Pending<'_, Vec<Voice>>;
    fn speak(&self, request: Request) -> Pending<'_, Box<dyn Reading>>;
    fn word_times(&self) -> bool {
        false
    }
}
