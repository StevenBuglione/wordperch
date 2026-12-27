#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

#[path = "readers/handing.rs"]
mod handing;
#[path = "readers/leaving.rs"]
mod leaving;
#[path = "readers/noting.rs"]
mod noting;
#[path = "readers/offered.rs"]
mod offered;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Draft, Failure, Problem, SignIn,
    Surface, TaskRequest, TaskResult,
};
use wordperch_providers_api::gate::{Outcome, Receipt, Usage};
use wordperch_store::Error;
use wordperch_store::{DATABASE_FILE, Store, migrations};

const PASSAGE: &str = "The keel bell rang twice before the tide turned.";

fn store() -> (tempfile::TempDir, Arc<Store>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
    )
    .unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
           VALUES('ann','c1',1,'Ann',x'01',1);",
    )
    .unwrap();
    drop(db);
    (dir, Arc::new(Store::open(&path).unwrap()))
}

#[derive(Clone)]
enum Act {
    Answer(Draft),
    Fail(Problem),
    Refuse(&'static str),
    NamedThenFail(Problem),
    Hang,
}

struct Scripted {
    declaration: Declaration,
    act: Mutex<Act>,
    leaves: Mutex<Disconnection>,
    readied: Mutex<Vec<String>>,
    usage: Option<Usage>,
}

struct KeySignIn {
    submitted: Arc<Mutex<Vec<String>>>,
}

impl SignIn for KeySignIn {
    fn authorize_url(&self) -> &'static str {
        "https://openrouter.ai/settings/keys"
    }
    fn domain(&self) -> &'static str {
        "openrouter.ai"
    }
    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        if pasted.starts_with("good") {
            Ok(pasted.to_owned())
        } else {
            Err(Failure::new(Problem::SignInCodeFormat))
        }
    }
    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        self.submitted.lock().unwrap().push(code);
        Box::pin(async { Ok(AccountStatus::Connected) })
    }
    fn cancel(&self) {}
}

fn usage(cost: i64) -> Usage {
    Usage {
        input_units: Some(10),
        output_units: Some(5),
        cost: Some(cost),
        currency: Some("USD".into()),
        estimated: false,
        reference: Some("gen-1".into()),
        model: Some("synthetic/model".into()),
        plan: None,
    }
}

impl AccountProvider for Scripted {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
    fn status<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }
    fn begin_sign_in<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async {
            let flow: Box<dyn SignIn> = Box::new(KeySignIn {
                submitted: Arc::default(),
            });
            Ok(flow)
        })
    }
    fn disconnect<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        let left = *self.leaves.lock().unwrap();
        Box::pin(async move { Ok(left) })
    }
    fn stand_by(&self, reader: &str) {
        self.readied.lock().unwrap().push(reader.to_owned());
    }
    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        let act = self.act.lock().unwrap().clone();
        Box::pin(async move {
            match act {
                Act::Answer(draft) => Ok(TaskResult { draft, usage: usage(7) }),
                Act::Fail(problem) => Err(Failure::new(problem)),
                Act::Refuse(why) => Err(Failure::with(Problem::Unavailable, why)),
                Act::NamedThenFail(problem) => {
                    (request.on_reference)("gen-1");
                    Err(Failure::new(problem))
                }
                Act::Hang => {
                    (request.on_reference)("gen-1");
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    Err(Failure::new(Problem::Failed))
                }
            }
        })
    }
    fn usage<'a>(&'a self, _reader: &'a str, _reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        let usage = self.usage.clone();
        Box::pin(async move { Ok(usage) })
    }
}

fn declaration() -> Declaration {
    Declaration {
        id: "openrouter".into(),
        label: "OpenRouter".into(),
        recipient: "OpenRouter".into(),
        payer: "reader".into(),
        tasks: vec![Capability {
            task: "explain",
            prose: false,
        }],
        cost: "Your credits.".into(),
        data_handling: "The passages.".into(),
        monogram: Some("OR".into()),
        via: None,
    }
}

fn scripted(act: Act, usage: Option<Usage>) -> (Arc<Scripted>, ReaderProviders) {
    let provider = Arc::new(Scripted {
        declaration: declaration(),
        act: Mutex::new(act),
        leaves: Mutex::new(Disconnection::Removed),
        readied: Mutex::default(),
        usage,
    });
    let readers = ReaderProviders::new(Arc::<Scripted>::clone(&provider));
    (provider, readers)
}

struct Recorded {
    refuse: bool,
    log: Mutex<Vec<String>>,
}

impl Recorded {
    fn new() -> Self {
        Self {
            refuse: false,
            log: Mutex::default(),
        }
    }
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

impl Receipt<wordperch_store::Sqlite> for Recorded {
    fn sending(&self) -> std::pin::Pin<Box<dyn Future<Output = wordperch_store::Result<()>> + Send + '_>> {
        Box::pin(async {
            if self.refuse {
                return Err(Error::Failure("intelligence_limit_daily"));
            }
            self.log.lock().unwrap().push("sending".into());
            Ok(())
        })
    }
    fn ceiling(&self) -> Option<i64> {
        Some(10_000)
    }
    fn reference(&self, id: &str) {
        self.log.lock().unwrap().push(format!("reference {id}"));
    }
    fn settle(&self, outcome: Outcome) {
        let name = match outcome {
            Outcome::Finished(_) => "finished",
            Outcome::Rejected(_) => "rejected",
            Outcome::Reconciled(_) => "reconciled",
            Outcome::Refused => "refused",
            Outcome::Unsent => "unsent",
            Outcome::Unknown => "unknown",
        };
        self.log.lock().unwrap().push(name.into());
    }
}

fn request(task: &str) -> TaskRequest {
    TaskRequest::new("ann", task, vec![PASSAGE.into()])
}

fn code(result: wordperch_store::Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(Error::Failure(code)) => code.to_owned(),
        other => format!("not a failure: {other:?}"),
    }
}

fn explanation(evidence: &str) -> Draft {
    Draft::Explanation {
        meaning: "A warning.".into(),
        evidence: evidence.into(),
    }
}

#[tokio::test]
async fn a_task_settles_its_receipt_as_it_ended() {
    let (_, readers) = scripted(Act::Answer(explanation("keel bell rang twice")), None);
    let receipt = Recorded::new();
    let done = readers.run("ann", request("explain"), &receipt).await.unwrap();
    assert_eq!(done.usage.cost, Some(7));
    assert_eq!(receipt.log(), ["sending", "finished"]);
    let (_, readers) = scripted(Act::Answer(explanation("not in the book")), None);
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "openrouter_failed"
    );
    assert_eq!(receipt.log(), ["sending", "rejected"]);
    let (_, readers) = scripted(Act::Fail(Problem::Quota), None);
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "openrouter_quota"
    );
    assert_eq!(receipt.log(), ["sending", "refused"]);
    let (_, readers) = scripted(Act::NamedThenFail(Problem::Failed), Some(usage(3)));
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "openrouter_failed"
    );
    assert_eq!(receipt.log(), ["sending", "reference gen-1", "reconciled"]);
    let (_, readers) = scripted(Act::NamedThenFail(Problem::Failed), None);
    let receipt = Recorded::new();
    readers.run("ann", request("explain"), &receipt).await.unwrap_err();
    assert_eq!(receipt.log(), ["sending", "reference gen-1", "unknown"]);
    let mut receipt = Recorded::new();
    receipt.refuse = true;
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "intelligence_limit_daily"
    );
    assert_eq!(receipt.log(), Vec::<String>::new());
}

#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

impl tracing::field::Visit for Warnings {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let mut said = self.0.lock().unwrap();
        said.push(format!("{field}={value:?}"));
    }
}

impl tracing::Subscriber for Warnings {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        *metadata.level() == tracing::Level::WARN
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        event.record(&mut self.clone());
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

#[tokio::test]
async fn a_question_refused_over_the_programs_image_is_logged_once_and_named_in_telemetry() {
    let untrusted = "The image was built from a recipe this server no longer trusts";
    let warnings = Warnings::default();
    let _listening = tracing::subscriber::set_default(warnings.clone());
    for (detail, name) in [
        (untrusted, "image_untrusted"),
        ("The image is no longer on this server", "image_missing"),
        ("is signed out", "signed_out"),
    ] {
        let (_, readers) = scripted(Act::Refuse(detail), None);
        let receipt = Recorded::new();
        let trace = wordperch_signals::Trace::fresh();
        let asked = trace
            .clone()
            .within(|| wordperch_signals::carry(readers.run("ann", request("explain"), &receipt)));
        assert_eq!(code(asked.await), "openrouter_unavailable");
        assert_eq!(trace.why().unwrap().reason.as_str(), name);
    }
    let said = warnings.0.lock().unwrap().clone();
    let named = |field: &str| {
        said.iter()
            .filter(|one| one.starts_with(field))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(named("program="), [r#"program="openrouter""#; 2], "{said:?}");
    assert_eq!(
        named("reason="),
        [r#"reason="image_untrusted""#, r#"reason="image_missing""#]
    );
}

#[tokio::test]
async fn only_permitted_tasks_run_and_prechecks_and_reasons_apply() {
    let (_, readers) = scripted(Act::Fail(Problem::Quota), None);
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("quiz"), &receipt).await),
        "intelligence_conflict"
    );
    assert_eq!(
        code(readers.run("ann", request("translate"), &receipt).await),
        "intelligence_conflict"
    );
    assert!(matches!(
        readers.run("bob", request("explain"), &receipt).await,
        Err(Error::Internal(_))
    ));
    let readers = readers
        .precheck(Arc::new(|reader: &str| {
            (reader == "ann").then_some("openrouter_free_consent_required")
        }))
        .explain(Arc::new(|_, reason| {
            if reason == "openrouter_quota" {
                "openrouter_free_busy"
            } else {
                reason
            }
        }));
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "openrouter_free_consent_required"
    );
    assert_eq!(receipt.log(), Vec::<String>::new());
    let readers = readers.precheck(Arc::new(|_| None));
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "openrouter_free_busy"
    );
}

#[tokio::test]
async fn one_task_per_reader_and_stop_ends_it() {
    let (_, readers) = scripted(Act::Hang, None);
    let readers = Arc::new(readers.waiting_at_most(Duration::from_millis(500)));
    let receipt = Arc::new(Recorded::new());
    let running = {
        let (readers, receipt) = (Arc::clone(&readers), Arc::clone(&receipt));
        tokio::spawn(async move { code(readers.run("ann", request("explain"), &*receipt).await) })
    };
    for _ in 0..200 {
        if receipt.log().len() >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(readers.busy("ann"));
    let other = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &other).await),
        "openrouter_busy"
    );
    assert_eq!(
        other.log(),
        Vec::<String>::new(),
        "a turn that waited in vain sends nothing"
    );

    let next = Arc::new(Recorded::new());
    let waiting = {
        let (readers, next) = (Arc::clone(&readers), Arc::clone(&next));
        tokio::spawn(async move { code(readers.run("ann", request("explain"), &*next).await) })
    };
    readers.cancel("ann");
    assert_eq!(running.await.unwrap(), "openrouter_cancelled");
    for _ in 0..200 {
        if next.log().len() >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(readers.busy("ann"), "the waiting turn runs next");
    waiting.abort();
    assert!(waiting.await.is_err());
    assert!(!readers.busy("ann"), "a dropped turn frees the account");
    assert_eq!(receipt.log(), ["sending", "reference gen-1", "unknown"]);
}

#[tokio::test]
async fn an_account_the_provider_refused_asks_to_be_connected_again() {
    let (_, readers) = scripted(Act::Fail(Problem::SignedOut), None);
    assert_eq!(readers.status("ann").await.unwrap(), AccountStatus::Connected);
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        "openrouter_signed_out"
    );
    assert_eq!(readers.status("ann").await.unwrap(), AccountStatus::SignedOut);
    assert_eq!(readers.status("bob").await.unwrap(), AccountStatus::Connected);
    let pending = readers.begin("ann", Surface::Web).await.unwrap();
    readers
        .complete("ann", Surface::Web, &pending.id, "good-key")
        .await
        .unwrap();
    assert_eq!(readers.status("ann").await.unwrap(), AccountStatus::Connected);
}

#[tokio::test]
async fn a_refused_sign_in_is_still_known_after_a_restart() {
    let (_dir, store) = store();
    let started = |act| scripted(act, None).1.remembering(&store);
    let before = started(Act::Fail(Problem::SignedOut));
    code(before.run("ann", request("explain"), &Recorded::new()).await);
    let after = started(Act::Fail(Problem::Failed));
    assert_eq!(after.status("ann").await.unwrap(), AccountStatus::SignedOut);
    assert_eq!(after.status("bob").await.unwrap(), AccountStatus::Connected);
    after.disconnect("ann").await.unwrap();
    let again = started(Act::Fail(Problem::Failed));
    assert_eq!(again.status("ann").await.unwrap(), AccountStatus::Connected);
}

#[tokio::test]
async fn an_account_is_readied_only_for_a_reader_who_could_ask_right_now() {
    let (provider, readers) = scripted(Act::Fail(Problem::SignedOut), None);
    let readied = || provider.readied.lock().unwrap().clone();
    let readers = readers.precheck(Arc::new(|reader: &str| (reader == "cat").then_some("not_yet")));
    readers.stand_by("ann");
    readers.stand_by("cat");
    assert_eq!(readied(), ["ann"]);
    code(readers.run("ann", request("explain"), &Recorded::new()).await);
    readers.stand_by("ann");
    assert_eq!(readied(), ["ann"], "the sign-in was refused");
    *provider.act.lock().unwrap() = Act::Hang;
    let readers = Arc::new(readers);
    let asked = TaskRequest {
        reader: "ben".into(),
        ..request("explain")
    };
    let running = {
        let readers = Arc::clone(&readers);
        tokio::spawn(async move { code(readers.run("ben", asked, &Recorded::new()).await) })
    };
    for _ in 0..200 {
        if readers.busy("ben") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(readers.busy("ben"));
    readers.stand_by("ben");
    assert_eq!(readied(), ["ann"], "an answer is already on its way");
    readers.cancel("ben");
    running.await.unwrap();
}

#[tokio::test]
async fn sign_ins_belong_to_one_reader_and_expire() {
    let clock = Arc::new(AtomicI64::new(1_000));
    let time = Arc::clone(&clock);
    let (_, readers) = scripted(Act::Fail(Problem::Failed), None);
    let readers = readers.clock(Arc::new(move || time.load(Ordering::SeqCst)));
    assert_eq!(
        code(readers.begin("ann", Surface::Tv).await),
        "openrouter_sign_in_on_tv"
    );
    let pending = readers.begin("ann", Surface::Phone).await.unwrap();
    assert_eq!((pending.domain.as_str(), pending.expires_at), ("openrouter.ai", 1_600));
    assert_eq!(pending.id.len(), 43);
    assert_eq!(readers.progress("ann", &pending.id), "waiting");
    assert_eq!(readers.progress("bob", &pending.id), "cancelled");
    assert_eq!(
        code(readers.complete("ann", Surface::Web, &pending.id, "bad").await),
        "openrouter_sign_in_code_format"
    );
    assert_eq!(
        code(readers.complete("bob", Surface::Web, &pending.id, "good").await),
        "openrouter_sign_in_invalid"
    );
    let done = readers
        .complete("ann", Surface::Web, &pending.id, "good-key")
        .await
        .unwrap();
    assert_eq!(done, AccountStatus::Connected);
    assert_eq!(
        code(readers.complete("ann", Surface::Web, &pending.id, "good-key").await),
        "openrouter_sign_in_invalid"
    );
    let first = readers.begin("ann", Surface::Web).await.unwrap();
    let second = readers.begin("ann", Surface::Web).await.unwrap();
    assert_eq!(readers.progress("ann", &first.id), "cancelled");
    clock.store(1_600, Ordering::SeqCst);
    assert_eq!(readers.progress("ann", &second.id), "expired");
    let third = readers.begin("ann", Surface::Web).await.unwrap();
    readers.cancel_sign_in("bob", &third.id);
    assert_eq!(readers.progress("ann", &third.id), "waiting");
    readers.cancel_sign_in("ann", &third.id);
    assert_eq!(readers.progress("ann", &third.id), "cancelled");
    assert!(readers.disconnect("ann").await.unwrap().removed);
}

#[tokio::test]
async fn a_handoff_is_redeemed_once_by_the_same_reader() {
    let clock = Arc::new(AtomicI64::new(5_000));
    let time = Arc::clone(&clock);
    let (_, readers) = scripted(Act::Fail(Problem::Failed), None);
    let readers = readers.clock(Arc::new(move || time.load(Ordering::SeqCst)));
    let reference = readers.handoff("ann", Surface::Tv).unwrap();
    assert_eq!((reference.reference.len(), reference.expires_at), (43, 5_300));
    assert_eq!(
        code(readers.redeem("ann", Surface::Tv, &reference.reference).await),
        "openrouter_sign_in_on_tv"
    );
    assert_eq!(
        code(readers.redeem("bob", Surface::Phone, &reference.reference).await),
        "openrouter_handoff_other_reader"
    );
    assert_eq!(
        code(readers.redeem("ann", Surface::Phone, &reference.reference).await),
        "openrouter_handoff_invalid"
    );
    let reference = readers.handoff("ann", Surface::Web).unwrap();
    let mut forged = reference.reference.clone();
    forged.replace_range(10..11, if &forged[10..11] == "A" { "B" } else { "A" });
    assert_eq!(
        code(readers.redeem("ann", Surface::Phone, &forged).await),
        "openrouter_handoff_invalid"
    );
    let pending = readers
        .redeem("ann", Surface::Phone, &reference.reference)
        .await
        .unwrap();
    assert_eq!(pending.domain, "openrouter.ai");
    for _ in 0..3 {
        readers.handoff("ann", Surface::Tv).unwrap();
    }
    assert_eq!(code(readers.handoff("ann", Surface::Tv)), "openrouter_sign_in_busy");
    readers.handoff("bob", Surface::Tv).unwrap();
    clock.store(5_300, Ordering::SeqCst);
    readers.handoff("ann", Surface::Tv).unwrap();
}
