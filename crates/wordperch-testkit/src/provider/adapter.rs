//! A server provider (`wordperch_intelligence::providers::AccountProvider`) as the contract's [`Provider`].
//!
//! The server keeps only the part of a declaration its routes show (`providers::Declaration`). A contract test gives
//! the whole one, restated from the provider's Kotlin `DECLARATION`, and [`Adapter::new`] refuses it unless every part
//! the server keeps agrees, so the restatement can't drift from what readers see. Listing models is the provider's own
//! call, passed in as a closure, since each server provider lists them its own way.

use std::sync::Arc;

use wordperch_intelligence::providers::{AccountProvider, Declaration as Shown};

use super::{
    AccountStatus, Accounts, BoxFuture, Declaration, Disconnection, Failure, ModelInfo, Outcome, Provider, SignIn,
    TaskRequest, Usage,
};

/// How a server provider lists a reader's models.
pub type Models = Arc<dyn Fn(String) -> BoxFuture<'static, Result<Vec<ModelInfo>, Failure>> + Send + Sync>;

/// A server provider with its whole declaration.
pub struct Adapter<P> {
    provider: P,
    declaration: Declaration,
    models: Models,
}

impl<P> std::fmt::Debug for Adapter<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Adapter({})", self.declaration.id)
    }
}

/// Where the restated declaration and the server's own disagree; empty when they agree.
pub fn disagreements(shown: &Shown, whole: &Declaration) -> Vec<String> {
    let mut out = Vec::new();
    let mut same = |name: &str, server: String, restated: String| {
        if server != restated {
            out.push(format!(
                "{name}: the server shows {server:?}, the declaration says {restated:?}"
            ));
        }
    };
    same("id", shown.id.into(), whole.id.clone());
    same("label", shown.label.into(), whole.label.clone());
    same("recipient", shown.recipient.into(), whole.recipient.clone());
    same("payer", shown.payer.into(), whole.payer.clone());
    same("cost", shown.cost.into(), whole.disclosure.cost.clone());
    same(
        "dataHandling",
        shown.data_handling.into(),
        whole.disclosure.data_handling.clone(),
    );
    let tasks = |list: Vec<(String, bool)>| format!("{list:?}");
    same(
        "tasks",
        tasks(shown.tasks.iter().map(|t| (t.task.to_owned(), t.prose)).collect()),
        tasks(whole.tasks.iter().map(|t| (t.task.clone(), t.prose)).collect()),
    );
    let branding = whole.branding.as_ref();
    same(
        "monogram",
        format!("{:?}", shown.monogram),
        format!("{:?}", branding.map(|b| b.monogram.as_str())),
    );
    same(
        "via",
        format!("{:?}", shown.via),
        format!("{:?}", branding.and_then(|b| b.via.as_deref())),
    );
    out
}

impl<P: AccountProvider> Adapter<P> {
    /// `provider` with its whole `declaration`, listing models with `models`.
    ///
    /// # Panics
    /// When the declaration disagrees with what the server shows of it.
    pub fn new(provider: P, declaration: Declaration, models: Models) -> Self {
        let disagree = disagreements(provider.declaration(), &declaration);
        assert!(disagree.is_empty(), "the restated declaration disagrees: {disagree:?}");
        Self {
            provider,
            declaration,
            models,
        }
    }

    /// The server provider itself.
    pub const fn inner(&self) -> &P {
        &self.provider
    }
}

impl<P: AccountProvider> Accounts for Adapter<P> {
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        self.provider.status(reader)
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        self.provider.begin_sign_in(reader)
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        self.provider.disconnect(reader)
    }
}

impl<P: AccountProvider> Provider for Adapter<P> {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn accounts(&self) -> Option<&dyn Accounts> {
        self.declaration.account.per_reader().then_some(self as &dyn Accounts)
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<Outcome, Failure>> {
        let ran = self.provider.run(request);
        Box::pin(async move { ran.await.map(Outcome::from) })
    }

    fn models<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Vec<ModelInfo>, Failure>> {
        (self.models)(reader.to_owned())
    }

    fn usage<'a>(&'a self, reader: &'a str, reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        self.provider.usage(reader, reference)
    }
}
