pub mod adapter;
pub mod contract;
pub mod declaration;
pub mod fake;
pub mod modality;
pub mod standin;
pub mod voice;
pub mod watch;

pub use declaration::{
    AccountModel, ActionCapability, Branding, Declaration, Destination, Disclosure, Execution, HarnessRecipe,
    LaunchMode, Modality, ModelDiscovery, ModelInfo, ModelSource, SignInMethod, TaskCapability,
};
pub use watch::SecretWatch;
pub use wordperch_intelligence_api::gate::Usage;
pub use wordperch_intelligence_api::providers::task::Citation;
pub use wordperch_intelligence_api::providers::task::{Draft, TaskRequest, TaskResult};
pub use wordperch_intelligence_api::providers::{AccountStatus, BoxFuture, Disconnection, Failure, Problem, SignIn};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub result: TaskResult,
    pub destinations: Vec<String>,
}

impl From<TaskResult> for Outcome {
    fn from(result: TaskResult) -> Self {
        Self {
            result,
            destinations: Vec::new(),
        }
    }
}

pub trait Accounts: Send + Sync {
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>>;
    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>>;
    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>>;
}

pub trait Provider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn accounts(&self) -> Option<&dyn Accounts>;
    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<Outcome, Failure>>;
    fn models<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Vec<ModelInfo>, Failure>> {
        let _ = reader;
        let declared = self
            .declaration()
            .models
            .as_ref()
            .map_or_else(Vec::new, |m| m.models.clone());
        Box::pin(async move { Ok(declared) })
    }
    fn usage<'a>(&'a self, _reader: &'a str, _reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        Box::pin(async { Ok(None) })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Steer {
    Count,
    Ungrounded,
    Limited,
    Interrupted,
    Revoked,
}

impl Steer {
    pub const ALL: [Self; 5] = [
        Self::Count,
        Self::Ungrounded,
        Self::Limited,
        Self::Interrupted,
        Self::Revoked,
    ];
}

pub trait Subject: Send + Sync {
    fn provider(&self) -> &dyn Provider;
    fn passage(&self) -> &str;
    fn good_code(&self) -> Option<String>;
    fn refused_code(&self) -> Option<String>;
    fn stall_next_run(&self);
    fn stalled(&self) -> bool;
    fn refuse_next_sign_in(&self) {}
    fn sent(&self) -> Option<usize> {
        None
    }
    fn unground_next_answer(&self) -> bool {
        false
    }
    fn limit_upstream(&self) -> bool {
        false
    }
    fn interrupt_next_answer(&self) -> bool {
        false
    }
    fn revoke(&self, _reader: &str) -> bool {
        false
    }
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
    fn configured_hosts(&self) -> Vec<String> {
        Vec::new()
    }
    fn waived(&self) -> Vec<(Steer, &'static str)> {
        Vec::new()
    }
    fn unreported_destinations(&self) -> Option<&'static str> {
        None
    }
}
