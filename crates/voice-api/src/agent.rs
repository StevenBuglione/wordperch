use std::pin::Pin;
use std::time::Duration;

use crate::live::Behind;
use wordperch_core::told::Told;
use wordperch_harness_api::{Conversation, Failure, Input, Output, Thinking, VoiceName, VoiceSpec};

pub const SAMPLE_RATE: u32 = 24_000;

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type Opened = Result<Box<dyn Talking>, Failure>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payer {
    Nobody,
    Owner,
    Reader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Codes {
    pub dropped: &'static str,
    pub unavailable: &'static str,
}

impl Default for Codes {
    fn default() -> Self {
        Self {
            dropped: "voice_dropped",
            unavailable: "voice_unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub id: String,
    pub name: String,
    pub label: String,
    pub monogram: String,
    pub destination: String,
    pub supplier: Option<String>,
    pub connects: Option<String>,
    pub kept: Option<Told>,
    pub payer: Payer,
    pub asks: bool,
    pub route: String,
    pub provider: String,
    pub account: Option<String>,
    pub sign_in: Option<String>,
    pub codes: Codes,
}

impl About {
    pub fn dropped(&self) -> String {
        format!("{}'s voice stopped. Tap Reconnect to try again.", self.name)
    }

    pub fn not_allowed(&self) -> String {
        format!(
            "WordPerch stopped the call because it couldn't keep {} to WordPerch's own tools.",
            self.name
        )
    }

    pub fn not_started(&self) -> String {
        format!(
            "{}'s voice can't start on this server right now. Try again later.",
            self.name
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing a voice can do"
)]
pub struct Abilities {
    pub languages: Vec<String>,
    pub voices: Vec<VoiceName>,
    pub typed: bool,
    pub opens: bool,
    pub interrupts: bool,
    pub functions: bool,
    pub actions: Vec<String>,
    pub hands_off: bool,
    pub tools: bool,
    pub thinking: Thinking,
    pub speaks_last: bool,
}

impl Abilities {
    pub fn voice(&self, picked: Option<&str>) -> Option<String> {
        let named = picked.and_then(|id| self.voices.iter().find(|voice| voice.id == id));
        named.or_else(|| self.voices.first()).map(|voice| voice.id.clone())
    }
}

impl From<&VoiceSpec> for Abilities {
    fn from(spec: &VoiceSpec) -> Self {
        Self {
            languages: spec.languages.clone(),
            voices: spec.voices.clone(),
            typed: spec.typed,
            opens: spec.opens,
            interrupts: spec.interrupts,
            functions: spec.functions,
            actions: spec.actions.clone(),
            hands_off: false,
            tools: false,
            thinking: spec.thinking.unwrap_or_default(),
            speaks_last: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    Off,
    NotForYou,
    SignedOut,
    Unavailable,
}

impl Obstacle {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::NotForYou => "not_for_you",
            Self::SignedOut => "signed_out",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub obstacle: Obstacle,
    pub code: &'static str,
    pub words: String,
}

pub trait Talking: std::fmt::Debug + Send {
    fn say(&mut self, input: Input) -> Pending<'_, ()>;
    fn heard(&mut self) -> Pending<'_, Option<Output>>;
    fn waited(&self) -> Option<Duration> {
        None
    }
    fn close(self: Box<Self>) -> Pending<'static, ()>;
}

pub trait VoiceAgent: std::fmt::Debug + Send + Sync {
    fn about(&self) -> &About;
    fn abilities(&self) -> &Abilities;
    fn refusal<'a>(&'a self, reader: &'a str) -> Pending<'a, Option<Refusal>>;
    fn stand_by(&self, _reader: &str) {}
    fn open<'a>(&'a self, reader: &'a str, talk: Conversation, behind: Option<Behind>) -> Pending<'a, Opened>;
}

#[cfg(test)]
mod tests;
