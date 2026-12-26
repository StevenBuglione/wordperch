mod settling;
mod standing_by;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use wordperch_store::{Error, Result, Store};

use super::agreements::{self, Agreement, Agreements, Disclosure};
use super::questions;
use super::task::{self, TaskRequest, TaskResult};
use super::turn_taking::{Running, TurnTaking};
use super::{AccountProvider, AccountStatus, Declaration, Disconnection, Failure, Problem, SignIn, Surface};
use crate::settings;
use settling::Settling;
use wordperch_intelligence_api::tasks::problems::EMPTY;
use wordperch_providers_api::gate::{Outcome, Receipt, Usage};
pub use wordperch_providers_api::readers::Pending;
pub use wordperch_providers_api::readers::QrReference;

pub const SIGN_IN_SECONDS: i64 = 600;
pub const HANDOFF_SECONDS: i64 = 300;
pub const RECONCILE: Duration = Duration::from_secs(15);

pub type OperatorFn = Arc<dyn Fn(&str) -> bool + Send + Sync>;
pub type PrecheckFn = Arc<dyn Fn(&str) -> Option<&'static str> + Send + Sync>;
pub type ExplainFn = Arc<dyn Fn(&str, &'static str) -> &'static str + Send + Sync>;
pub type ClockFn = Arc<dyn Fn() -> i64 + Send + Sync>;

struct Flow {
    owner: String,
    sign_in: Arc<dyn SignIn>,
    expires: i64,
}

struct Handoff {
    owner: String,
    digest: [u8; 32],
    expires: i64,
}

pub struct ReaderProviders {
    provider: Arc<dyn AccountProvider>,
    operator: Option<OperatorFn>,
    precheck: PrecheckFn,
    explain: ExplainFn,
    now: ClockFn,
    flows: Mutex<HashMap<String, Flow>>,
    handoffs: Mutex<HashMap<String, Handoff>>,
    turns: TurnTaking,
    refused: Mutex<HashSet<String>>,
    store: Option<Arc<Store>>,
    agreements: Option<Agreements>,
}

impl std::fmt::Debug for ReaderProviders {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ReaderProviders({})", self.provider.declaration().id)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ReaderProviders {
    pub fn new(provider: Arc<dyn AccountProvider>) -> Self {
        Self {
            provider,
            operator: None,
            precheck: Arc::new(|_| None),
            explain: Arc::new(|_, reason| reason),
            now: Arc::new(super::now),
            flows: Mutex::default(),
            handoffs: Mutex::default(),
            turns: TurnTaking::default(),
            refused: Mutex::default(),
            store: None,
            agreements: None,
        }
    }

    #[must_use]
    pub fn remembering(mut self, store: &Arc<Store>) -> Self {
        let known = store.read(|db| settings::refused(db, self.id())).unwrap_or_default();
        self.refused = Mutex::new(known.into_iter().collect());
        self.store = Some(Arc::clone(store));
        self
    }

    #[must_use]
    pub fn agreeing(mut self, agreements: Option<Agreements>) -> Self {
        self.agreements = agreements;
        self
    }

    #[must_use]
    pub fn operator(mut self, operator: OperatorFn) -> Self {
        self.operator = Some(operator);
        self
    }

    #[must_use]
    pub fn precheck(mut self, precheck: PrecheckFn) -> Self {
        self.precheck = precheck;
        self
    }

    #[must_use]
    pub fn explain(mut self, explain: ExplainFn) -> Self {
        self.explain = explain;
        self
    }

    #[must_use]
    pub fn waiting_at_most(mut self, patience: Duration) -> Self {
        self.turns.patience = patience;
        self
    }

    #[must_use]
    pub fn clock(mut self, now: ClockFn) -> Self {
        self.now = now;
        self
    }

    pub fn declaration(&self) -> &Declaration {
        self.provider.declaration()
    }

    pub fn provider(&self) -> &Arc<dyn AccountProvider> {
        &self.provider
    }

    fn id(&self) -> &str {
        &self.provider.declaration().id
    }

    fn code(&self, suffix: &str) -> Error {
        Error::Failure(super::code(self.id(), suffix))
    }

    pub fn reason(&self, problem: Problem) -> &'static str {
        if problem == Problem::Unsupported {
            "intelligence_conflict"
        } else {
            super::code(self.id(), problem.wire())
        }
    }

    fn guarded<T>(&self, result: std::result::Result<T, Failure>) -> Result<T> {
        result.map_err(|failure| {
            tracing::debug!(provider = self.id(), %failure, "a reader's provider refused");
            Error::Failure(self.reason(failure.problem))
        })
    }

    fn connection(reader: &str) -> Result<()> {
        if super::valid_reader(reader) {
            Ok(())
        } else {
            Err(Error::Internal("Failed requirement."))
        }
    }

    fn operated_by(&self, reader: &str) -> bool {
        self.operator.as_ref().is_none_or(|allowed| allowed(reader))
    }

    fn sign_in_allowed(&self, reader: &str) -> Result<()> {
        if !self.operated_by(reader) {
            return Err(self.code("operator_only"));
        }
        Ok(())
    }

    pub fn disclosure(&self) -> Option<&Disclosure> {
        self.agreements.as_ref().map(|asked| &asked.disclosure)
    }

    pub fn agreement(&self, reader: &str) -> Result<Agreement> {
        let Some(Agreements { disclosure, store }) = &self.agreements else {
            return Ok(Agreement::Given);
        };
        store.read(|db| agreements::given(db, reader, self.id(), disclosure))
    }

    pub fn agree(&self, reader: &str, version: &str, adult: bool) -> Result<()> {
        Self::connection(reader)?;
        self.sign_in_allowed(reader)?;
        let Some(Agreements { disclosure, store }) = &self.agreements else {
            return Ok(());
        };
        if version != disclosure.version {
            return Err(self.code("agreement_changed"));
        }
        if disclosure.adults_only && !adult {
            return Err(self.code("adults_only"));
        }
        let time = (self.now)();
        store.write(|db| agreements::agree(db, reader, self.id(), disclosure, adult, time))
    }

    fn agreement_kept(&self, reader: &str) -> Result<()> {
        if self.agreement(reader)? == Agreement::Given {
            Ok(())
        } else {
            Err(self.code("agreement_required"))
        }
    }

    fn prune(&self) {
        let time = (self.now)();
        let expired: Vec<Flow> = {
            let mut flows = lock(&self.flows);
            let ids: Vec<String> = flows
                .iter()
                .filter(|(_, f)| f.expires <= time)
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| flows.remove(id)).collect()
        };
        for flow in expired {
            flow.sign_in.cancel();
        }
        lock(&self.handoffs).retain(|_, h| h.expires > time);
    }

    fn cancel_flows_of(&self, reader: &str) {
        let mine: Vec<Flow> = {
            let mut flows = lock(&self.flows);
            let ids: Vec<String> = flows
                .iter()
                .filter(|(_, f)| f.owner == reader)
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| flows.remove(id)).collect()
        };
        for flow in mine {
            flow.sign_in.cancel();
        }
    }

    pub async fn status(&self, reader: &str) -> Result<AccountStatus> {
        Self::connection(reader)?;
        if self.agreement(reader)? != Agreement::Given {
            return Ok(AccountStatus::SignedOut);
        }
        let status = self.guarded(self.provider.status(reader).await)?;
        let refused = status == AccountStatus::Connected && lock(&self.refused).contains(reader);
        Ok(if refused { AccountStatus::SignedOut } else { status })
    }

    fn accepted(&self, reader: &str) {
        if lock(&self.refused).remove(reader) {
            self.remember(reader, false);
        }
    }

    fn refused(&self, reader: &str) {
        if lock(&self.refused).insert(reader.to_owned()) {
            self.remember(reader, true);
        }
    }

    fn remember(&self, reader: &str, refused: bool) {
        let Some(store) = &self.store else { return };
        if let Err(problem) = store.write(|db| settings::set_refused(db, self.id(), reader, refused)) {
            tracing::warn!(provider = self.id(), %problem, "whether a sign-in still works could not be saved");
        }
    }

    pub fn handoff(&self, reader: &str, _surface: Surface) -> Result<QrReference> {
        Self::connection(reader)?;
        self.sign_in_allowed(reader)?;
        self.prune();
        let mut handoffs = lock(&self.handoffs);
        if handoffs.values().filter(|h| h.owner == reader).count() >= 3 {
            return Err(self.code("sign_in_busy"));
        }
        let reference = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
        let expires = (self.now)() + HANDOFF_SECONDS;
        handoffs.insert(
            key(&reference),
            Handoff {
                owner: reader.to_owned(),
                digest: wordperch_crypto::tokens::verifier(&reference),
                expires,
            },
        );
        Ok(QrReference {
            reference,
            expires_at: expires,
        })
    }

    pub async fn redeem(&self, reader: &str, surface: Surface, reference: &str) -> Result<Pending> {
        if surface == Surface::Tv {
            return Err(self.code("sign_in_on_tv"));
        }
        self.prune();
        let held = {
            let mut handoffs = lock(&self.handoffs);
            let found = handoffs
                .get(&key(reference))
                .is_some_and(|h| wordperch_crypto::tokens::verifier_matches(reference, &h.digest));
            if found { handoffs.remove(&key(reference)) } else { None }
        };
        let held = held.ok_or_else(|| self.code("handoff_invalid"))?;
        if held.owner != reader {
            return Err(self.code("handoff_other_reader"));
        }
        self.begin(reader, surface).await
    }

    pub async fn begin(&self, reader: &str, surface: Surface) -> Result<Pending> {
        if surface == Surface::Tv {
            return Err(self.code("sign_in_on_tv"));
        }
        Self::connection(reader)?;
        self.sign_in_allowed(reader)?;
        self.agreement_kept(reader)?;
        self.prune();
        self.cancel_flows_of(reader);
        let sign_in: Arc<dyn SignIn> = Arc::from(self.guarded(self.provider.begin_sign_in(reader).await)?);
        let id = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
        let expires = (self.now)() + SIGN_IN_SECONDS;
        let pending = Pending {
            id: id.clone(),
            authorize_url: sign_in.authorize_url().to_owned(),
            domain: sign_in.domain().to_owned(),
            expires_at: expires,
            user_code: sign_in.user_code().map(str::to_owned),
        };
        lock(&self.flows).insert(
            id,
            Flow {
                owner: reader.to_owned(),
                sign_in,
                expires,
            },
        );
        Ok(pending)
    }

    pub async fn complete(&self, reader: &str, surface: Surface, flow: &str, code: &str) -> Result<AccountStatus> {
        if surface == Surface::Tv {
            return Err(self.code("sign_in_on_tv"));
        }
        self.prune();
        let sign_in = {
            let flows = lock(&self.flows);
            flows
                .get(flow)
                .filter(|f| f.owner == reader)
                .map(|f| Arc::clone(&f.sign_in))
        };
        let sign_in = sign_in.ok_or_else(|| self.code("sign_in_invalid"))?;
        let prepared = self.guarded(sign_in.prepare(code))?;
        let removed = {
            let mut flows = lock(&self.flows);
            let same = flows.get(flow).is_some_and(|f| Arc::ptr_eq(&f.sign_in, &sign_in));
            if same { flows.remove(flow) } else { None }
        };
        if removed.is_none() {
            return Err(self.code("sign_in_invalid"));
        }
        let status = self.guarded(sign_in.submit(prepared).await)?;
        if status == AccountStatus::Connected {
            self.accepted(reader);
        }
        Ok(status)
    }

    pub fn progress(&self, reader: &str, flow: &str) -> &'static str {
        let mut flows = lock(&self.flows);
        let Some(held) = flows.get(flow).filter(|f| f.owner == reader) else {
            return "cancelled";
        };
        if held.expires <= (self.now)() {
            if let Some(gone) = flows.remove(flow) {
                gone.sign_in.cancel();
            }
            return "expired";
        }
        match held.sign_in.finished() {
            None => "waiting",
            Some(true) => {
                flows.remove(flow);
                self.accepted(reader);
                "connected"
            }
            Some(false) => {
                flows.remove(flow);
                "refused"
            }
        }
    }

    pub fn cancel_sign_in(&self, reader: &str, flow: &str) {
        let gone = {
            let mut flows = lock(&self.flows);
            if flows.get(flow).is_some_and(|f| f.owner == reader) {
                flows.remove(flow)
            } else {
                None
            }
        };
        if let Some(gone) = gone {
            gone.sign_in.cancel();
        }
    }

    pub async fn disconnect(&self, reader: &str) -> Result<bool> {
        Self::connection(reader)?;
        self.cancel_flows_of(reader);
        self.cancel(reader);
        self.accepted(reader);
        let removed = self.guarded(self.provider.disconnect(reader).await)? == Disconnection::Removed;
        if let Some(store) = self.store.as_ref().filter(|_| removed) {
            store.write(|db| questions::forget(db, reader, self.id()))?;
        }
        if let Some(Agreements { store, .. }) = self.agreements.as_ref().filter(|_| removed) {
            store.write(|db| agreements::forget(db, reader, self.id()))?;
        }
        Ok(removed)
    }

    pub fn cancel(&self, reader: &str) {
        self.turns.stop(reader);
    }

    pub fn busy(&self, reader: &str) -> bool {
        self.turns.busy(reader)
    }

    fn permits(&self, reader: &str, task: &str) -> bool {
        self.operated_by(reader) && self.declaration().tasks.iter().any(|c| c.task == task)
    }

    pub async fn usage(&self, reader: &str, reference: &str) -> Option<Usage> {
        tokio::time::timeout(RECONCILE, self.provider.usage(reader, reference))
            .await
            .ok()
            .and_then(std::result::Result::ok)
            .flatten()
    }

    pub async fn run(
        &self,
        reader: &str,
        request: TaskRequest,
        receipt: &dyn Receipt<wordperch_store::Sqlite>,
    ) -> Result<TaskResult> {
        if request.reader != reader {
            return Err(Error::Internal("Failed requirement."));
        }
        Self::connection(reader)?;
        if !KNOWN_TASKS.contains(&request.task.as_str()) || !self.permits(reader, &request.task) {
            return Err(Error::Failure("intelligence_conflict"));
        }
        self.agreement_kept(reader)?;
        if let Some(reason) = (self.precheck)(reader) {
            return Err(Error::Failure(reason));
        }
        let Some(turn) = self.turns.next(reader).await else {
            return Err(self.code("busy"));
        };
        let mut settling = Settling::new(receipt);
        let result = self.attempt(reader, request, &turn.running, &mut settling).await;
        drop(turn);
        if settling.recorded && !settling.settled {
            let reference = settling
                .reference
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let billed = match reference.filter(|_| settling.called) {
                Some(reference) => self.usage(reader, &reference).await,
                None => None,
            };
            settling.settle(match billed {
                Some(usage) => Outcome::Reconciled(usage),
                None if settling.called => Outcome::Unknown,
                None => Outcome::Unsent,
            });
        }
        result
    }

    async fn attempt(
        &self,
        reader: &str,
        request: TaskRequest,
        running: &Running,
        settling: &mut Settling<'_>,
    ) -> Result<TaskResult> {
        let cancelled = self.code("cancelled");
        settling.receipt.sending().await?;
        settling.recorded = true;
        if running.is_stopped() {
            return Err(cancelled);
        }
        settling.called = true;
        let trace = wordperch_signals::current();
        if let Some(trace) = &trace {
            trace.starts_over();
        }
        let (sender, mut names) = tokio::sync::mpsc::unbounded_channel::<String>();
        let bounded = bounded(request.clone(), settling, sender);
        let run = self.provider.run(bounded);
        tokio::pin!(run);
        let ran = loop {
            tokio::select! {
                ran = &mut run => break ran,
                Some(id) = names.recv() => settling.receipt.reference(&id),
                () = running.stopped() => return Err(cancelled),
            }
        };
        while let Ok(id) = names.try_recv() {
            settling.receipt.reference(&id);
        }
        let result = match ran {
            Ok(result) => result,
            Err(failure) => {
                if failure.problem == Problem::SignedOut {
                    self.refused(reader);
                }
                if failure.problem.refusal() {
                    settling.settle(Outcome::Refused);
                }
                tracing::debug!(provider = self.id(), %failure, "a reader's task failed");
                crate::harness::warn_of_the_image(self.id(), failure.detail.as_deref());
                if let Some(trace) = &trace {
                    crate::harness::supply(trace, failure.detail.as_deref());
                }
                return Err(Error::Failure((self.explain)(reader, self.reason(failure.problem))));
            }
        };
        match task::check(&request, result.draft) {
            Ok(draft) => {
                settling.settle(Outcome::Finished(result.usage.clone()));
                Ok(TaskResult {
                    draft,
                    usage: result.usage,
                })
            }
            Err(failure) => {
                settling.settle(Outcome::Rejected(result.usage));
                Err(Error::Failure(if request.prose || request.thread.is_some() {
                    EMPTY
                } else {
                    self.reason(failure.problem)
                }))
            }
        }
    }
}

fn bounded(
    mut request: TaskRequest,
    settling: &Settling<'_>,
    named: tokio::sync::mpsc::UnboundedSender<String>,
) -> TaskRequest {
    request.max_cost = settling.receipt.ceiling().or(request.max_cost);
    let kept = Arc::clone(&settling.reference);
    let outer = Arc::clone(&request.on_reference);
    request.on_reference = Arc::new(move |id: &str| {
        let first = {
            let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
            let first = kept.is_none();
            if first {
                *kept = Some(id.to_owned());
            }
            first
        };
        if first {
            drop(named.send(id.to_owned()));
            outer(id);
        }
    });
    request
}

const KNOWN_TASKS: [&str; 8] = [
    "explain",
    "ask",
    "recap",
    "quiz",
    "xray",
    "word",
    "study_prompt",
    "chapter_summary",
];

fn key(reference: &str) -> String {
    reference.chars().take(8).collect()
}
