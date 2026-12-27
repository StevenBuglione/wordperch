pub use crate::rules::ahead::Ahead;

use super::acts::Floor;
use crate::Hosts;
use crate::config::Config;
use crate::rules::scope::Scope;
use crate::tasks::model::ModelChoice;
use crate::threads::SharedAccounts;
use std::future::Future;
use wordperch_core::db::Db;
use wordperch_harness_api::{EarlierMessage, Failure};
use wordperch_providers_api::BoxFuture;
use wordperch_providers_api::task::Aloud;
use wordperch_voice_api::VoiceAgent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    Text(String),
    Binary(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    Text(String),
    Binary(Vec<u8>),
    Close(u16, String),
}

pub trait Wire: Send + Sync {
    fn recv(&mut self) -> impl std::future::Future<Output = Option<Incoming>> + Send;
    fn send(&self, frame: Outgoing) -> impl std::future::Future<Output = ()> + Send;
    fn text(&self, value: &serde_json::Value) -> impl std::future::Future<Output = ()> + Send {
        self.send(Outgoing::Text(value.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max: i64,
    pub idle: i64,
    pub listen: i64,
    pub recheck: i64,
    pub quiet: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max: 15 * 60,
            idle: 3 * 60,
            listen: 30,
            recheck: 10,
            quiet: 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    SignIn,
    Ai,
    Voice,
}

impl Lost {
    pub const fn code(self) -> &'static str {
        match self {
            Self::SignIn => "sign_in_required",
            Self::Ai => "permission_denied",
            Self::Voice => "voice_agent_not_found",
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::SignIn => super::SIGN_IN,
            Self::Ai => super::AI_OFF,
            Self::Voice => super::NO_SUCH_AGENT,
        }
    }
}

#[derive(Clone)]
pub struct Reading {
    pub href: String,
    pub offset: i32,
    pub until: Option<i32>,
    pub tracked: bool,
    pub lost: std::sync::Arc<dyn Fn() -> Option<Lost> + Send + Sync>,
}

impl std::fmt::Debug for Reading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reading")
            .field("tracked", &self.tracked)
            .finish_non_exhaustive()
    }
}

pub struct Saves<D: Db, I: Hosts<D>> {
    pub threads: std::sync::Arc<I::Threads>,
    pub accounts: SharedAccounts<D, I::ReaderAccounts>,
    pub choice: Option<ModelChoice>,
}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Saves<D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saves")
            .field("choice", &self.choice)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct Question {
    pub id: String,
    pub text: String,
    pub aloud: Aloud,
    pub over: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

pub trait Backing: Send + Sync {
    fn ask(&self, question: Question) -> BoxFuture<'static, Result<String, String>>;
    fn stop(&self, id: &str);
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing the app asked for"
)]
pub struct Talk<D: Db, I: Hosts<D>> {
    pub id: String,
    pub known: Option<String>,
    pub saves: Option<Saves<D, I>>,
    pub tasks: std::sync::Arc<I::Tasks>,
    pub agent: std::sync::Arc<dyn VoiceAgent>,
    pub backing: Option<std::sync::Arc<dyn Backing>>,
    pub reader: String,
    pub book: Option<String>,
    pub title: String,
    pub passage: String,
    pub read: Option<Scope>,
    pub brief: Option<String>,
    pub ahead: Ahead,
    pub thread: Option<String>,
    pub earlier: Vec<EarlierMessage>,
    pub model: Option<String>,
    pub shows: bool,
    pub thinks: bool,
    pub cards: bool,
    pub spoken: bool,
    pub language: String,
    pub voice: Option<String>,
    pub actions: Vec<String>,
    pub floor: Floor,
    pub numbered: bool,
    pub reading: Reading,
    pub live: bool,
    pub pages: super::Pages,
    pub purpose: Option<super::purpose::Recap>,
    pub limits: Limits,
}

pub struct Sample<D: Db, I: Hosts<D>> {
    pub tasks: std::sync::Arc<I::Tasks>,
    pub agent: std::sync::Arc<dyn VoiceAgent>,
    pub reader: String,
    pub voice: Option<String>,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unheard {
    Limit(&'static str),
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    pub answer: String,
    pub spoken: bool,
    pub millis: u64,
}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Talk<D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Talk")
            .field("agent", &self.agent)
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Sample<D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sample")
            .field("agent", &self.agent)
            .field("voice", &self.voice)
            .finish_non_exhaustive()
    }
}

pub trait SessionCalls<D: Db, I: Hosts<D>> {
    fn deny(socket: &impl Wire, code: &str, words: &str) -> impl Future<Output = ()> + Send;
    fn talk<C: Config<D>>(talk: Talk<D, I>, socket: &mut impl Wire) -> impl Future<Output = ()> + Send;
    fn sample<C: Config<D>>(
        sample: Sample<D, I>,
        tell: impl FnOnce(Result<Vec<u8>, Unheard>) + Send,
    ) -> impl Future<Output = ()> + Send;
    fn trial(agent: &dyn VoiceAgent, ask: bool) -> impl Future<Output = Result<Trial, Failure>> + Send;
}

pub const POLICY: u16 = 1008;
pub const NORMAL: u16 = 1000;
pub const INTERNAL: u16 = 1011;
