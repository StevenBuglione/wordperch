//! The AI provider contract kit (#96, #71, #269): what every provider passes, ported from Kotlin
//! `plugins/testing/provider-contract`. [`contract`] is `ProviderContract` (20 checks), run with
//! [`crate::provider_contract!`] on a [`Subject`]: a provider with its stand-in upstream, never a real account, key or
//! program. [`fake::FakeProvider`] is the complete stand-in provider the kit checks itself with. [`modality`] is
//! `ModalityContracts` (13 checks) and [`voice`] is `VoiceContracts` (8), run on the stand-ins of [`standin`].
//!
//! A provider here is the [`Provider`] trait, Kotlin's `IntelligenceProvider`: its whole [`Declaration`], each reader's
//! [`Accounts`], its models, one task and the provider's own record of a request. The server's providers
//! (`wordperch_intelligence::providers::AccountProvider`) carry less, so their contract tests wrap them in
//! [`adapter::Adapter`] with the declaration restated from Kotlin.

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
pub use wordperch_intelligence::gate::Usage;
pub use wordperch_intelligence::providers::task::Citation;
pub use wordperch_intelligence::providers::{
    AccountStatus, BoxFuture, Disconnection, Draft, Failure, Problem, SignIn, TaskRequest, TaskResult,
};

/// What one task returned (Kotlin `TaskResult`), with every host it reached (Kotlin `Usage.destinations`, which the
/// server's receipts don't keep, so its own `Usage` has no such field).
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

/// Each reader's own account (Kotlin `ReaderAccounts`).
pub trait Accounts: Send + Sync {
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>>;
    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>>;
    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>>;
}

/// An AI provider (Kotlin `IntelligenceProvider`).
pub trait Provider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    /// Present exactly when the declaration's account is per reader.
    fn accounts(&self) -> Option<&dyn Accounts>;
    /// One task the declaration lists. Dropping the future stops the work.
    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<Outcome, Failure>>;
    /// The models `reader` may choose now; listing sends no passage.
    fn models<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Vec<ModelInfo>, Failure>> {
        let _ = reader;
        let declared = self
            .declaration()
            .models
            .as_ref()
            .map_or_else(Vec::new, |m| m.models.clone());
        Box::pin(async move { Ok(declared) })
    }
    /// The provider's own record of a request it already sent, read again without sending anything.
    fn usage<'a>(&'a self, _reader: &'a str, _reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        Box::pin(async { Ok(None) })
    }
}

/// The checks that steer the stand-in (Kotlin `ProviderContract.Steer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Steer {
    /// [`Subject::sent`]: what reached the stand-in.
    Count,
    /// [`Subject::unground_next_answer`]: an answer that quotes text not in the passage.
    Ungrounded,
    /// [`Subject::limit_upstream`]: an upstream that can't write the declared formats.
    Limited,
    /// [`Subject::interrupt_next_answer`]: a reply cut off after the request was sent.
    Interrupted,
    /// [`Subject::revoke`]: a reader's key or sign-in withdrawn at the provider. Only for per-reader accounts.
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

/// One provider under test with its stand-in upstream (Kotlin `ProviderContract.Subject`). A steering method returns
/// whether it drove the stand-in: `false` (the default) is Kotlin's `UnsupportedOperationException`.
pub trait Subject: Send + Sync {
    fn provider(&self) -> &dyn Provider;
    /// Synthetic text the stand-in can explain, with grounded evidence.
    fn passage(&self) -> &str;
    /// A code the stand-in's sign-in accepts; `None` when readers have no sign-in.
    fn good_code(&self) -> Option<String>;
    /// A code in the right shape that the stand-in refuses.
    fn refused_code(&self) -> Option<String>;
    /// Makes the next task wait for cancellation instead of answering.
    fn stall_next_run(&self);
    /// Whether the stalled task has reached the stand-in, which now holds it until it is cancelled.
    fn stalled(&self) -> bool;
    /// For a device-code sign-in: the provider refuses the next sign-in.
    fn refuse_next_sign_in(&self) {}
    /// How many task requests reached the stand-in's model since the subject opened.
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
    /// Withdraws `reader`'s key or sign-in at the stand-in, without telling the provider.
    fn revoke(&self, _reader: &str) -> bool {
        false
    }
    /// Every secret the stand-in uses besides the codes. None may reach a log or a result.
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
    /// The addresses the subject pointed the provider at, which a task may report besides its declared hosts.
    fn configured_hosts(&self) -> Vec<String> {
        Vec::new()
    }
    /// The steered checks this subject's stand-in can't drive, each with the reason.
    fn waived(&self) -> Vec<(Steer, &'static str)> {
        Vec::new()
    }
    /// Why tasks report no destinations, when they can't: Rust's receipts keep none, so the server's providers
    /// report none, and the contract's "a remote task names where it went" can't hold for them. `None` checks it.
    fn unreported_destinations(&self) -> Option<&'static str> {
        None
    }
}
