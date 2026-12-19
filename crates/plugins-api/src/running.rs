use std::collections::BTreeSet;
use std::future::Future;
use std::time::Duration;

use crate::library::Caller;
use crate::types::{BookQuery, Contributions, MetadataCandidate, Request, Response, ViewAction, ViewRequest};

pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);
pub const RENDER_TIMEOUT: Duration = Duration::from_secs(5);
pub const LOOKUP_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallError {
    #[error("the plugin is not running")]
    Unavailable,
    #[error("the plugin took too long")]
    Timeout,
    #[error("the plugin failed: {0}")]
    Failed(String),
}

pub trait Running: std::fmt::Debug + Send + Sync + 'static {
    fn id(&self) -> &str;

    fn name(&self) -> &str;

    fn granted(&self) -> &BTreeSet<String>;

    fn contributions(&self) -> &Contributions;

    fn handle(
        &self,
        caller: &Caller,
        request: Request,
        limit: Duration,
    ) -> impl Future<Output = Result<Response, CallError>> + Send;

    fn render(
        &self,
        caller: &Caller,
        view: &str,
        request: ViewRequest,
        limit: Duration,
    ) -> impl Future<Output = Result<Option<String>, CallError>> + Send;

    fn act(
        &self,
        caller: &Caller,
        view: &str,
        action: ViewAction,
        limit: Duration,
    ) -> impl Future<Output = Result<Option<String>, CallError>> + Send;

    fn lookup(
        &self,
        source: &str,
        query: &BookQuery,
        limit: Duration,
    ) -> impl Future<Output = Result<Vec<MetadataCandidate>, CallError>> + Send;

    fn ready(
        &self,
        caller: &Caller,
        assistant: &str,
        limit: Duration,
    ) -> impl Future<Output = Result<bool, CallError>> + Send;
}
