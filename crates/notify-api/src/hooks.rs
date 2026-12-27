use crate::automations::Outcome;
use crate::automations::Record;
use crate::automations::Target;
use crate::targets::Event;
use std::future::Future;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub plugin: String,
    pub id: String,
    pub label: String,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Called {
    Delivered,
    Refused {
        message: String,
        retry: bool,
        retry_after: Option<i64>,
    },
    Unavailable,
    TimedOut,
    Failed,
}

pub trait Hooks: Sync {
    fn hooks(&self) -> Vec<Hook>;

    fn deliver(&self, plugin: &str, hook: &str, event: &Event) -> impl Future<Output = Called> + Send;
}

pub trait HooksCalls<D: Db> {
    fn record_chosen(db: &D::Conn, record: &Record) -> Result<bool, D::Failure>;
    fn targets(db: &D::Conn, principal: &str, running: &[Hook]) -> Result<Vec<Target>, D::Failure>;
    fn deliver(
        hooks: &impl Hooks,
        chosen: bool,
        record: &Record,
        event: &Event,
    ) -> impl ::core::future::Future<Output = Outcome> + Send;
    fn test(
        hooks: &impl Hooks,
        chosen: bool,
        record: &Record,
        now: i64,
        language: wordperch_core::language::Language,
    ) -> impl ::core::future::Future<Output = Result<Outcome, D::Failure>> + Send;
}

impl<H: Hooks> Hooks for Option<H> {
    fn hooks(&self) -> Vec<Hook> {
        self.as_ref().map_or_else(Vec::new, Hooks::hooks)
    }

    fn deliver(&self, plugin: &str, hook: &str, event: &Event) -> impl Future<Output = Called> + Send {
        let call = self.as_ref().map(|host| host.deliver(plugin, hook, event));
        async move {
            match call {
                Some(call) => call.await,
                None => Called::Unavailable,
            }
        }
    }
}
