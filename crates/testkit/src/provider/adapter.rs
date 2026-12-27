use std::sync::Arc;

use wordperch_core::language::Language;
use wordperch_providers_api::{AccountProvider, Declaration as Shown};

use super::{
    AccountStatus, Accounts, BoxFuture, Declaration, Disconnection, Failure, ModelInfo, Outcome, Provider, SignIn,
    TaskRequest, Usage,
};

pub type Models = Arc<dyn Fn(String) -> BoxFuture<'static, Result<Vec<ModelInfo>, Failure>> + Send + Sync>;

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

pub fn disagreements(shown: &Shown, whole: &Declaration) -> Vec<String> {
    let mut out = Vec::new();
    let mut same = |name: &str, server: String, restated: String| {
        if server != restated {
            out.push(format!(
                "{name}: the server shows {server:?}, the declaration says {restated:?}"
            ));
        }
    };
    same("id", shown.id.to_string(), whole.id.clone());
    same("label", shown.label.to_string(), whole.label.clone());
    same("recipient", shown.recipient.to_string(), whole.recipient.clone());
    same("payer", shown.payer.to_string(), whole.payer.clone());
    same(
        "cost",
        shown.cost.pick(Language::English).to_owned(),
        whole.disclosure.cost.clone(),
    );
    same(
        "dataHandling",
        shown.data_handling.pick(Language::English).to_owned(),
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
    pub fn new(provider: P, declaration: Declaration, models: Models) -> Self {
        let disagree = disagreements(provider.declaration(), &declaration);
        assert!(disagree.is_empty(), "the restated declaration disagrees: {disagree:?}");
        Self {
            provider,
            declaration,
            models,
        }
    }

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
        let accounts: &dyn Accounts = self;
        self.declaration.account.per_reader().then_some(accounts)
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
