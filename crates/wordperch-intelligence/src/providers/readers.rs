//! Core's side of one provider whose readers each have their own account (Kotlin `ReaderProviders`, #96). The
//! provider runs tasks and its own sign-in; everything that is policy is here:
//!
//! - every call acts for the signed-in reader only, and no method names another reader;
//! - the TV only shows a single-use QR reference, which the same reader's phone redeems;
//! - sign-in flows (600 s, one per reader) and handoffs (300 s, at most three) are held here, in this process's
//!   memory (S24), by digest or secret id;
//! - one task per reader at a time, cancellable by that reader;
//! - a task runs only when the reader's connection permits it on its inference path;
//! - provider failures become `<provider id>_<problem>` reasons that carry no content.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use wordperch_accounts::{Error, Result};

use super::task::{self, TaskRequest, TaskResult};
use super::{AccountProvider, AccountStatus, Declaration, Disconnection, Failure, Identity, Problem, SignIn, Surface};
use crate::gate::{Outcome, Receipt, Usage};

/// How long a sign-in stays open.
pub const SIGN_IN_SECONDS: i64 = 600;
/// How long a QR handoff stays valid.
pub const HANDOFF_SECONDS: i64 = 300;
/// One read of a provider's record of a request.
pub const RECONCILE: Duration = Duration::from_secs(15);

pub type OperatorFn = Arc<dyn Fn(&str) -> bool + Send + Sync>;
pub type PrecheckFn = Arc<dyn Fn(&str) -> Option<&'static str> + Send + Sync>;
pub type ExplainFn = Arc<dyn Fn(&str, &'static str) -> &'static str + Send + Sync>;
pub type ClockFn = Arc<dyn Fn() -> i64 + Send + Sync>;

/// What a reader's device may show of a sign-in. The address is the provider's own page.
#[derive(Clone, PartialEq, Eq)]
pub struct Pending {
    pub id: String,
    pub authorize_url: String,
    pub domain: String,
    pub expires_at: i64,
    pub user_code: Option<String>,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pending(redacted)")
    }
}

/// A single-use reference for a QR code. It carries no token, code or personal data.
#[derive(Clone, PartialEq, Eq)]
pub struct QrReference {
    pub reference: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for QrReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("QrReference(redacted)")
    }
}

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

/// A reader's running task: Stop wakes it.
#[derive(Default)]
struct Running {
    stopped: AtomicBool,
    wake: Notify,
}

impl Running {
    fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake.notify_waiters();
        self.wake.notify_one();
    }

    async fn stopped(&self) {
        while !self.stopped.load(Ordering::SeqCst) {
            self.wake.notified().await;
        }
    }
}

/// Core's side of one provider's reader accounts.
pub struct ReaderProviders {
    provider: Arc<dyn AccountProvider>,
    identity: Identity,
    operator: OperatorFn,
    precheck: PrecheckFn,
    explain: ExplainFn,
    now: ClockFn,
    flows: Mutex<HashMap<String, Flow>>,
    handoffs: Mutex<HashMap<String, Handoff>>,
    running: Mutex<HashMap<String, Arc<Running>>>,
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
    pub fn new(provider: Arc<dyn AccountProvider>, identity: Identity) -> Self {
        Self {
            provider,
            identity,
            operator: Arc::new(|_| false),
            precheck: Arc::new(|_| None),
            explain: Arc::new(|_, reason| reason),
            now: Arc::new(super::now),
            flows: Mutex::default(),
            handoffs: Mutex::default(),
            running: Mutex::default(),
        }
    }

    /// Whether a reader operates this server, from the owner's switch (ChatGPT's route serves only them).
    #[must_use]
    pub fn operator(mut self, operator: OperatorFn) -> Self {
        self.operator = operator;
        self
    }

    /// Why a reader's task can't run now, checked before anything is recorded or sent.
    #[must_use]
    pub fn precheck(mut self, precheck: PrecheckFn) -> Self {
        self.precheck = precheck;
        self
    }

    /// The reason a reader is told for a failed task, from the usual one.
    #[must_use]
    pub fn explain(mut self, explain: ExplainFn) -> Self {
        self.explain = explain;
        self
    }

    /// The clock, in seconds; tests only.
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

    fn id(&self) -> &'static str {
        self.provider.declaration().id
    }

    fn code(&self, suffix: &str) -> Error {
        Error::Failure(super::code(self.id(), suffix))
    }

    /// `<id>_<problem>`, or `intelligence_conflict` for a task the provider doesn't take.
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

    /// A route that serves only the operator refuses everyone else before anything starts.
    fn sign_in_allowed(&self, reader: &str) -> Result<()> {
        if self.identity == Identity::ChatGpt && !(self.operator)(reader) {
            return Err(self.code("operator_only"));
        }
        Ok(())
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
        self.guarded(self.provider.status(reader).await)
    }

    /// For a screen that can't open the provider's page, the TV included: a single-use reference for a QR code.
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

    /// The phone that scanned the QR code. Another reader, a reused or expired reference, or a TV fails.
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

    /// Starts the provider's own sign-in for this reader. One pending sign-in per reader at a time.
    pub async fn begin(&self, reader: &str, surface: Surface) -> Result<Pending> {
        if surface == Surface::Tv {
            return Err(self.code("sign_in_on_tv"));
        }
        Self::connection(reader)?;
        self.sign_in_allowed(reader)?;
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

    /// Passes the reader's one-time code once to their own sign-in. Returns only the account category.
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
        // A code in the wrong shape never reaches the provider and keeps the sign-in open.
        let prepared = self.guarded(sign_in.prepare(code))?;
        let removed = {
            let mut flows = lock(&self.flows);
            let same = flows.get(flow).is_some_and(|f| Arc::ptr_eq(&f.sign_in, &sign_in));
            if same { flows.remove(flow) } else { None }
        };
        if removed.is_none() {
            return Err(self.code("sign_in_invalid"));
        }
        self.guarded(sign_in.submit(prepared).await)
    }

    /// Where a device-code sign-in stands: `waiting`, `connected`, `refused`, `expired` or `cancelled`.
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

    /// The provider's own sign-out, after ending the reader's sign-ins and running task. False when unconfirmed.
    pub async fn disconnect(&self, reader: &str) -> Result<bool> {
        Self::connection(reader)?;
        self.cancel_flows_of(reader);
        self.cancel(reader);
        Ok(self.guarded(self.provider.disconnect(reader).await)? == Disconnection::Removed)
    }

    /// Stops the reader's running task.
    pub fn cancel(&self, reader: &str) {
        if let Some(running) = lock(&self.running).get(reader) {
            running.stop();
        }
    }

    /// Whether the reader has a task running here.
    pub fn busy(&self, reader: &str) -> bool {
        lock(&self.running).contains_key(reader)
    }

    /// Whether this route may run `task` for `reader` (`ReaderConnection.permits`).
    fn permits(&self, reader: &str, task: &str) -> bool {
        let operator = self.identity != Identity::ChatGpt || (self.operator)(reader);
        operator && self.identity.qualified().contains(&task) && self.declaration().tasks.iter().any(|c| c.task == task)
    }

    /// The provider's own record of a request it already sent, read without sending anything. `None` when it has
    /// none yet, keeps none, or can't be asked now.
    pub async fn usage(&self, reader: &str, reference: &str) -> Option<Usage> {
        tokio::time::timeout(RECONCILE, self.provider.usage(reader, reference))
            .await
            .ok()
            .and_then(std::result::Result::ok)
            .flatten()
    }

    /// One task for this reader with their own account only. One task per reader at a time; [`Self::cancel`] stops
    /// it. `receipt` is written just before the provider is called and settled however the task ends.
    pub async fn run(&self, reader: &str, request: TaskRequest, receipt: &dyn Receipt) -> Result<TaskResult> {
        if request.reader != reader {
            return Err(Error::Internal("Failed requirement."));
        }
        Self::connection(reader)?;
        if !KNOWN_TASKS.contains(&request.task.as_str()) || !self.permits(reader, &request.task) {
            return Err(Error::Failure("intelligence_conflict"));
        }
        if let Some(reason) = (self.precheck)(reader) {
            return Err(Error::Failure(reason));
        }
        let running = Arc::new(Running::default());
        {
            let mut all = lock(&self.running);
            if all.contains_key(reader) {
                return Err(self.code("busy"));
            }
            all.insert(reader.to_owned(), Arc::clone(&running));
        }
        let mut settling = Settling::new(receipt);
        let result = self.attempt(reader, request, &running, &mut settling).await;
        {
            let mut all = lock(&self.running);
            if all.get(reader).is_some_and(|r| Arc::ptr_eq(r, &running)) {
                all.remove(reader);
            }
        }
        if settling.recorded && !settling.settled {
            // Before the call nothing was sent. After it, a stopped or failed task may still have run: bill it as the
            // provider's own record says if it has one yet, otherwise leave it unknown. Never send again.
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
        if running.stopped.load(Ordering::SeqCst) {
            return Err(cancelled);
        }
        settling.called = true;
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
                // The provider says it never ran the task, so nothing can have been charged.
                if failure.problem.refusal() {
                    settling.settle(Outcome::Refused);
                }
                tracing::debug!(provider = self.id(), %failure, "a reader's task failed");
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
                // The provider ran and reported its usage; only the draft is unusable. Keep what it charged.
                settling.settle(Outcome::Rejected(result.usage));
                Err(Error::Failure(self.reason(failure.problem)))
            }
        }
    }
}

/// The request with the receipt's spend bound, and its reference kept (and sent on) the first time the provider
/// names it.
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
            let _ = named.send(id.to_owned());
            outer(id);
        }
    });
    request
}

/// Every task a provider may be asked for (`IntelligenceTask`).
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

/// The key a handoff is held under: its reference's first eight characters.
fn key(reference: &str) -> String {
    reference.chars().take(8).collect()
}

/// A task's receipt as it is written and settled, once.
struct Settling<'a> {
    receipt: &'a dyn Receipt,
    reference: Arc<Mutex<Option<String>>>,
    recorded: bool,
    called: bool,
    settled: bool,
}

impl<'a> Settling<'a> {
    fn new(receipt: &'a dyn Receipt) -> Self {
        Self {
            receipt,
            reference: Arc::default(),
            recorded: false,
            called: false,
            settled: false,
        }
    }

    fn settle(&mut self, outcome: Outcome) {
        if !self.settled {
            self.settled = true;
            self.receipt.settle(outcome);
        }
    }
}
