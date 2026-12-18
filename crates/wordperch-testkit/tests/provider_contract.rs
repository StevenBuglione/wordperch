//! The fake provider passes the provider contract and drives every steered check (Kotlin
//! `FakeProviderContractTest`, `HouseholdFakeContractTest` and `AccountModelsFakeContractTest`), so the kit itself is
//! known to pass a provider that does everything right.

use std::sync::Arc;

use wordperch_testkit::provider::fake::{self, Fake, FakeProvider};
use wordperch_testkit::provider::{AccountModel, Destination, ModelDiscovery, ModelSource, Provider, Steer, Subject};

/// The fake, steered directly.
struct Steered {
    fake: Fake,
    good: Option<&'static str>,
    configured: Vec<String>,
}

impl Subject for Steered {
    fn provider(&self) -> &dyn Provider {
        &self.fake
    }

    fn passage(&self) -> &str {
        fake::PASSAGE
    }

    fn good_code(&self) -> Option<String> {
        self.good.map(str::to_owned)
    }

    fn refused_code(&self) -> Option<String> {
        self.good.map(|_| fake::REFUSED_CODE.to_owned())
    }

    fn stall_next_run(&self) {
        self.fake.get().stall_next_run();
    }

    fn stalled(&self) -> bool {
        self.fake.get().stalled()
    }

    fn sent(&self) -> Option<usize> {
        Some(self.fake.get().ran().len())
    }

    fn unground_next_answer(&self) -> bool {
        self.fake.get().unground_next_answer();
        true
    }

    fn limit_upstream(&self) -> bool {
        self.fake.get().limited.store(true, std::sync::atomic::Ordering::SeqCst);
        true
    }

    fn interrupt_next_answer(&self) -> bool {
        self.fake.get().interrupt_next_answer();
        true
    }

    fn revoke(&self, reader: &str) -> bool {
        self.fake.get().revoke(reader);
        true
    }

    fn configured_hosts(&self) -> Vec<String> {
        self.configured.clone()
    }

    fn waived(&self) -> Vec<(Steer, &'static str)> {
        Vec::new()
    }
}

mod fake_provider {
    use super::*;

    async fn open() -> Arc<dyn Subject> {
        Arc::new(Steered {
            fake: Fake::new(FakeProvider::default()),
            good: Some(fake::GOOD_CODE),
            configured: Vec::new(),
        })
    }

    wordperch_testkit::provider_contract!(open);
}

/// A household model with no accounts passes the contract too: the per-reader checks don't apply.
mod household_fake {
    use super::*;

    async fn open() -> Arc<dyn Subject> {
        let mut declaration = fake::declaration();
        declaration.destination = Destination::Local;
        declaration.recipient = "local".into();
        declaration.payer = "local".into();
        declaration.account = AccountModel::None;
        declaration.disclosure.sign_in = None;
        declaration.hosts = Vec::new();
        if let Some(branding) = declaration.branding.as_mut() {
            branding.site = None;
        }
        Arc::new(Steered {
            fake: Fake::new(FakeProvider::new(declaration)),
            good: None,
            configured: vec![fake::LOCAL_HOST.into()],
        })
    }

    wordperch_testkit::provider_contract!(open);
}

/// A provider whose models come from each reader's own account lists them only for a reader who is signed in.
mod account_models_fake {
    use super::*;

    async fn open() -> Arc<dyn Subject> {
        let mut declaration = fake::declaration();
        declaration.models = Some(ModelDiscovery {
            source: ModelSource::Account,
            models: Vec::new(),
        });
        Arc::new(Steered {
            fake: Fake::new(FakeProvider::new(declaration)),
            good: Some(fake::GOOD_CODE),
            configured: Vec::new(),
        })
    }

    wordperch_testkit::provider_contract!(open);
}
