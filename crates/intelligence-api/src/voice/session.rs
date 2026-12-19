use crate::Hosts;
use crate::config::Config;
use std::future::Future;
use wordperch_core::db::Db;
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
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max: 15 * 60,
            idle: 3 * 60,
            listen: 30,
        }
    }
}

pub struct Talk<D: Db, I: Hosts<D>> {
    pub tasks: std::sync::Arc<I::Tasks>,
    pub provider: I::CodexProvider,
    pub reader: String,
    pub book: String,
    pub title: String,
    pub passage: String,
    pub spoken: bool,
    pub limits: Limits,
}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Talk<D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Talk")
            .field("tasks", &self.tasks)
            .field("provider", &self.provider)
            .field("reader", &self.reader)
            .field("book", &self.book)
            .field("title", &self.title)
            .field("passage", &self.passage)
            .field("spoken", &self.spoken)
            .field("limits", &self.limits)
            .finish()
    }
}

pub trait SessionCalls<D: Db, I: Hosts<D>> {
    fn deny(socket: &impl Wire, code: &str, words: &str) -> impl Future<Output = ()> + Send;
    fn talk<C: Config<D>>(talk: Talk<D, I>, socket: &mut impl Wire) -> impl Future<Output = ()> + Send;
}

pub const POLICY: u16 = 1008;
pub const NORMAL: u16 = 1000;
pub const INTERNAL: u16 = 1011;
