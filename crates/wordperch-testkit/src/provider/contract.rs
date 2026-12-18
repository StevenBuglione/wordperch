//! The checks every AI provider passes (Kotlin `ProviderContract`, 20 checks). A provider's test runs them all with
//! [`crate::provider_contract!`], given an async function that opens a fresh [`Subject`]. Each check opens its own
//! subjects, and after it the kit checks that no code, key or token reached a log, a failure or a result.
//!
//! These checks cover the provider's side of the boundary. Core's own policy (who may ask, from where, consent, one
//! task per reader, receipts) is tested in the server.

#![allow(clippy::expect_used, reason = "the checks fail a test by panicking")]

use std::fmt::Debug;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use regex::Regex;
use wordperch_domain::kotlin;
use wordperch_intelligence::providers::task::{StudySpec, check};

use super::declaration::{MODALITY_TASKS, TASKS};
use super::{
    AccountStatus, BoxFuture, Destination, Disconnection, Draft, Execution, Failure, ModelSource, Outcome, Problem,
    SecretWatch, SignInMethod, Steer, Subject, TaskRequest,
};

/// Opens a fresh subject.
pub type Open = Box<dyn Fn() -> BoxFuture<'static, Arc<dyn Subject>> + Send + Sync>;

/// The subjects one check opened, and what it saw.
pub struct Kit {
    open: Open,
    opened: Vec<Arc<dyn Subject>>,
    watch: SecretWatch,
}

impl Debug for Kit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kit({} opened)", self.opened.len())
    }
}

impl Kit {
    pub fn new(open: impl Fn() -> BoxFuture<'static, Arc<dyn Subject>> + Send + Sync + 'static) -> Self {
        Self {
            open: Box::new(open),
            opened: Vec::new(),
            watch: SecretWatch::new(),
        }
    }

    pub async fn open(&mut self) -> Arc<dyn Subject> {
        let subject = (self.open)().await;
        self.opened.push(Arc::clone(&subject));
        subject
    }

    pub const fn watch(&self) -> &SecretWatch {
        &self.watch
    }

    /// After a check: no subject's codes or secrets reached anything the check saw. Closes the subjects.
    pub fn finish(self) {
        let secrets: Vec<String> = self
            .opened
            .iter()
            .flat_map(|s| {
                let mut all: Vec<String> = s.good_code().into_iter().chain(s.refused_code()).collect();
                all.extend(s.secrets());
                all
            })
            .collect();
        self.watch.check(&secrets);
    }
}

const A: &str = "reader-a";
const B: &str = "reader-b";

fn per_reader(subject: &dyn Subject) -> bool {
    subject.provider().declaration().account.per_reader()
}

fn device_code(subject: &dyn Subject) -> bool {
    let recipe = subject.provider().declaration().recipe.as_ref();
    recipe.is_some_and(|r| r.sign_in == SignInMethod::DeviceCode)
}

fn steers(subject: &dyn Subject, steer: Steer) -> bool {
    !subject.waived().iter().any(|(s, _)| *s == steer) && (steer != Steer::Revoked || per_reader(subject))
}

fn counted(subject: &dyn Subject) -> Option<usize> {
    steers(subject, Steer::Count).then(|| subject.sent()).flatten()
}

fn request(subject: &dyn Subject, reader: &str, task: &str) -> TaskRequest {
    TaskRequest::new(reader, task, vec![subject.passage().to_owned()])
}

/// The failure `call` must end in, recorded for the secrets check.
async fn failure<T: Debug>(watch: &SecretWatch, call: impl Future<Output = Result<T, Failure>>) -> Failure {
    match call.await {
        Err(failure) => {
            watch.saw(&failure);
            failure
        }
        Ok(value) => panic!("expected a failure, got {value:?}"),
    }
}

/// Runs `request`, which must succeed, and records what it returned.
async fn run_task(watch: &SecretWatch, subject: &dyn Subject, request: TaskRequest) -> Outcome {
    let task = request.task.clone();
    let outcome = subject.provider().run(request).await;
    watch.saw(&outcome);
    outcome.unwrap_or_else(|f| panic!("{task} failed: {f}"))
}

/// Signs `reader` in with the stand-in's own flow, when readers have accounts.
async fn connect(subject: &dyn Subject, reader: &str) {
    let Some(accounts) = subject.provider().accounts() else {
        return;
    };
    let sign_in = accounts.begin_sign_in(reader).await.expect("a sign-in starts");
    assert!(
        sign_in.authorize_url().starts_with("https://"),
        "sign-in opens the provider's own https page"
    );
    let code = if device_code(subject) {
        assert!(
            sign_in.user_code().is_some_and(|c| !kotlin::is_blank(c)),
            "a device sign-in shows a code"
        );
        String::new()
    } else {
        assert_eq!(sign_in.user_code(), None);
        subject.good_code().expect("a stand-in code")
    };
    let prepared = sign_in.prepare(&code).expect("the code's shape is accepted");
    assert_eq!(
        sign_in.submit(prepared).await.expect("connected"),
        AccountStatus::Connected
    );
}

static SUBJECT: LazyLock<Regex> = LazyLock::new(|| Regex::new("[A-Z][a-z]+").expect("pattern"));
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z]{4,}").expect("pattern"));

fn study(mode: &str, count: i32, lens: Option<&str>, depth: Option<&str>) -> StudySpec {
    StudySpec {
        mode: mode.to_owned(),
        count,
        lens: lens.map(str::to_owned),
        depth: depth.map(str::to_owned),
        focus: Vec::new(),
    }
}

/// The request a declared task needs, or with `single` its one-draft form; `None` for a task with no draft to check.
fn format_request(subject: &dyn Subject, reader: &str, task: &str, single: bool) -> Option<TaskRequest> {
    let passage = subject.passage();
    let named = SUBJECT.find(passage).map_or("it", |m| m.as_str()).to_owned();
    let word = WORD.find(passage).map_or_else(
        || kotlin::trim(passage).split(' ').next().unwrap_or_default().to_owned(),
        |m| m.as_str().to_owned(),
    );
    let mut ask = request(subject, reader, task);
    match task {
        "explain" | "study_prompt" | "chapter_summary" | "recap" | "quiz" if single => {}
        "ask" => ask.question = Some("What happens here?".to_owned()),
        "xray" => {
            ask.question = Some(format!("Who is {named}?"));
            ask.subject = Some(named);
        }
        "word" => ask.word = Some(word),
        "recap" => ask.study = Some(study("recap", 5, None, Some("quick"))),
        "quiz" => ask.study = Some(study("quiz", 2, None, None)),
        _ => return None,
    }
    Some(ask)
}

/// The first single-draft task the provider declares, as the request it needs.
fn first_task(subject: &dyn Subject, reader: &str) -> TaskRequest {
    let tasks = subject.provider().declaration().task_names();
    tasks
        .iter()
        .find_map(|t| format_request(subject, reader, t, true))
        .expect("a task with a draft")
}

/// `request`'s task, passages, question, subject and word, and nothing else.
fn plain(request: &TaskRequest) -> TaskRequest {
    let mut plain = TaskRequest::new(&request.reader, &request.task, request.passages.clone());
    plain.question.clone_from(&request.question);
    plain.subject.clone_from(&request.subject);
    plain.word.clone_from(&request.word);
    plain
}

fn named(request: &TaskRequest, model: &str) -> TaskRequest {
    let mut named = plain(request);
    named.model = Some(model.to_owned());
    named
}

fn failure_text(failure: &Failure) -> String {
    format!("{failure} {}", failure.detail.as_deref().unwrap_or_default())
}

pub async fn the_declaration_is_complete_and_consistent(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    let declaration = subject.provider().declaration();
    assert_eq!(declaration.problems(), Vec::<String>::new());
    assert_eq!(
        declaration.account.per_reader(),
        subject.provider().accounts().is_some(),
        "reader accounts exactly when each reader has one"
    );
    assert_eq!(
        declaration.execution == Execution::Harness,
        declaration.recipe.is_some(),
        "a recipe exactly for a harness"
    );
    assert!(
        declaration.tasks.iter().all(|t| TASKS.contains(&t.task.as_str())),
        "a text provider declares reading tasks only"
    );
    if per_reader(subject) && !device_code(subject) {
        assert!(
            subject.good_code().is_some(),
            "a per-reader provider needs a stand-in sign-in"
        );
        assert!(subject.refused_code().is_some());
    }
}

pub async fn every_steered_check_is_driven_or_waived(kit: &mut Kit) {
    let subject = kit.open().await;
    for (steer, reason) in subject.waived() {
        assert!(kotlin::utf16_len(reason) >= 12, "waiving {steer:?} needs a reason");
    }
    for steer in Steer::ALL.into_iter().filter(|s| steers(&*subject, *s)) {
        let driven = kit.open().await;
        let drove = match steer {
            Steer::Count => driven.sent().is_some(),
            Steer::Ungrounded => driven.unground_next_answer(),
            Steer::Limited => driven.limit_upstream(),
            Steer::Interrupted => driven.interrupt_next_answer(),
            Steer::Revoked => driven.revoke(A),
        };
        assert!(
            drove,
            "the subject neither drives {steer:?} nor waives it with a reason"
        );
    }
}

pub async fn an_undeclared_task_is_refused_before_anything_runs(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await;
    let before = counted(subject);
    let declared = subject.provider().declaration().task_names();
    let undeclared = TASKS
        .iter()
        .chain(&MODALITY_TASKS)
        .filter(|t| !declared.iter().any(|d| d == *t));
    for task in undeclared {
        let refused = failure(&kit.watch, subject.provider().run(request(subject, A, task))).await;
        assert_eq!(refused.problem, Problem::Unsupported, "{task}");
    }
    assert_eq!(before, counted(subject), "nothing was sent");
}

/// Core draws every provider's badge and name itself, from what the declaration registers (#202).
pub async fn the_provider_is_branded_for_core_to_draw(kit: &mut Kit) {
    let subject = kit.open().await;
    let declaration = subject.provider().declaration();
    let branding = declaration.branding.as_ref().expect("declare the provider's branding");
    assert_eq!(branding.problems(declaration), Vec::<String>::new());
    assert!(
        branding.name(&declaration.label).starts_with(&declaration.label),
        "the provider's own name comes first"
    );
}

/// The models it lists are ones it serves (#202): listing sends nothing, each runs what it runs and refuses the rest.
pub async fn the_models_it_lists_are_ones_it_serves(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    let discovery = subject
        .provider()
        .declaration()
        .models
        .clone()
        .expect("declare where the models come from");
    connect(subject, A).await;
    let declared = subject.provider().declaration().task_names();
    let before = counted(subject);
    let listed = subject.provider().models(A).await.expect("the models");
    assert_eq!(before, counted(subject), "listing models sends nothing");
    kit.watch.saw(&listed);
    for model in &listed {
        assert_eq!(model.problems(&declared), Vec::<String>::new(), "{}", model.id);
    }
    let ids: std::collections::BTreeSet<_> = listed.iter().map(|m| &m.id).collect();
    assert_eq!(listed.len(), ids.len(), "each model is listed once");
    match discovery.source {
        ModelSource::Default => assert!(listed.is_empty(), "a provider's own default lists no models"),
        ModelSource::Declared => assert_eq!(discovery.models, listed, "exactly the declared models"),
        ModelSource::Configured => assert_eq!(1, listed.len(), "exactly the model this server names"),
        ModelSource::Account => assert!(!listed.is_empty(), "a connected account lists its models"),
    }
    for model in listed.iter().take(3) {
        let runs = if model.tasks.is_empty() {
            declared.clone()
        } else {
            model.tasks.clone()
        };
        let Some(ask) = runs.iter().find_map(|t| format_request(subject, A, t, true)) else {
            continue;
        };
        run_task(&kit.watch, subject, named(&ask, &model.id)).await;
        let others = declared.iter().filter(|t| !runs.contains(t));
        let Some(other) = others.into_iter().find_map(|t| format_request(subject, A, t, true)) else {
            continue;
        };
        let sent = counted(subject);
        let refused = failure(&kit.watch, subject.provider().run(named(&other, &model.id))).await;
        assert_eq!(refused.problem, Problem::Unsupported, "{} {}", model.id, other.task);
        assert_eq!(sent, counted(subject), "a task the model doesn't run sends nothing");
    }
}

/// An account's own model list needs that reader's sign-in or key; listing it signed out sends nothing.
pub async fn a_signed_out_reader_lists_no_account_models(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    let source = subject.provider().declaration().models.as_ref().map(|m| m.source);
    if source != Some(ModelSource::Account) {
        return;
    }
    let before = counted(subject);
    let refused = failure(&kit.watch, subject.provider().models(A)).await;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert_eq!(before, counted(subject));
}

pub async fn a_model_the_provider_does_not_serve_is_refused_before_anything_runs(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await;
    let before = counted(subject);
    let other = named(&first_task(subject, A), "unknown/model-0");
    let refused = failure(&kit.watch, subject.provider().run(other)).await;
    assert_eq!(refused.problem, Problem::Unsupported);
    assert_eq!(before, counted(subject), "nothing was sent");
}

pub async fn a_signed_out_reader_runs_nothing(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !per_reader(subject) {
        return;
    }
    let before = counted(subject);
    let refused = failure(&kit.watch, subject.provider().run(request(subject, A, "explain"))).await;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert!(!failure_text(&refused).contains(subject.passage()));
    let accounts = subject.provider().accounts().expect("accounts");
    assert_eq!(accounts.status(A).await.expect("status"), AccountStatus::SignedOut);
    assert_eq!(before, counted(subject), "nothing was sent");
}

pub async fn each_reader_uses_only_their_own_account(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !per_reader(subject) {
        return;
    }
    let accounts = subject.provider().accounts().expect("accounts");
    connect(subject, A).await;
    assert_eq!(accounts.status(B).await.expect("status"), AccountStatus::SignedOut);
    run_task(&kit.watch, subject, request(subject, A, "explain")).await;
    let refused = failure(&kit.watch, subject.provider().run(request(subject, B, "explain"))).await;
    assert_eq!(refused.problem, Problem::SignedOut);
    connect(subject, B).await;
    // Disconnecting one reader leaves the other connected.
    assert_eq!(
        accounts.disconnect(A).await.expect("disconnect"),
        Disconnection::Removed
    );
    assert_eq!(accounts.status(A).await.expect("status"), AccountStatus::SignedOut);
    assert_eq!(accounts.status(B).await.expect("status"), AccountStatus::Connected);
    let refused = failure(&kit.watch, subject.provider().run(request(subject, A, "explain"))).await;
    assert_eq!(refused.problem, Problem::SignedOut);
    // Disconnecting a reader who never connected is not an error.
    assert_eq!(
        accounts.disconnect("reader-c").await.expect("disconnect"),
        Disconnection::Removed
    );
}

/// A key or sign-in withdrawn at the provider ends that reader's tasks as signed out, for every task, with no draft.
pub async fn a_revoked_account_runs_no_task(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Revoked) {
        return;
    }
    connect(subject, A).await;
    assert!(subject.revoke(A), "revoked");
    let tasks = subject.provider().declaration().task_names();
    for ask in tasks.iter().filter_map(|t| format_request(subject, A, t, true)) {
        let task = ask.task.clone();
        let refused = failure(&kit.watch, subject.provider().run(ask)).await;
        assert_eq!(refused.problem, Problem::SignedOut, "{task}");
    }
}

pub async fn a_second_line_or_refused_code_never_connects_and_is_never_repeated(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !per_reader(subject) {
        return;
    }
    let accounts = subject.provider().accounts().expect("accounts");
    if device_code(subject) {
        // Nothing pasted is ever passed on, and a sign-in the provider refuses never connects.
        let sign_in = accounts.begin_sign_in(A).await.expect("a sign-in starts");
        let pasted = sign_in.prepare("pasted-text\nsecond-line").expect_err("refused");
        kit.watch.saw(&pasted);
        assert_eq!(pasted.problem, Problem::SignInCodeFormat);
        assert!(!pasted.detail.as_deref().unwrap_or_default().contains("pasted-text"));
        sign_in.cancel();
        subject.refuse_next_sign_in();
        let refused = after_cancel(|| accounts.begin_sign_in(A))
            .await
            .expect("a sign-in starts");
        let submitted = match refused.prepare("") {
            Ok(code) => refused.submit(code).await,
            Err(failure) => Err(failure),
        };
        let submitted = failure(&kit.watch, async { submitted }).await;
        assert_eq!(submitted.problem, Problem::SignInFailed);
    } else {
        let sign_in = accounts.begin_sign_in(A).await.expect("a sign-in starts");
        let good = subject.good_code().expect("a code");
        let two_lines = sign_in.prepare(&format!("{good}\nsecond-line")).expect_err("refused");
        kit.watch.saw(&two_lines);
        assert_eq!(two_lines.problem, Problem::SignInCodeFormat);
        let refused_code = subject.refused_code().expect("a refused code");
        let submitted = match sign_in.prepare(&refused_code) {
            Ok(code) => sign_in.submit(code).await,
            Err(failure) => Err(failure),
        };
        let refused = failure(&kit.watch, async { submitted }).await;
        assert_eq!(refused.problem, Problem::SignInFailed);
    }
    assert_eq!(accounts.status(A).await.expect("status"), AccountStatus::SignedOut);
}

pub async fn an_explanation_cites_the_passage(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if subject.provider().declaration().task("explain").is_none() {
        return;
    }
    connect(subject, A).await;
    let outcome = run_task(&kit.watch, subject, request(subject, A, "explain")).await;
    let Draft::Explanation { meaning, evidence } = outcome.result.draft else {
        panic!("not an explanation")
    };
    assert!(
        !kotlin::is_blank(&evidence) && subject.passage().contains(&evidence),
        "evidence is an exact substring of the passage"
    );
    assert!(!kotlin::is_blank(&meaning));
}

/// Every declared format comes back as its own draft, grounded in the passage with nothing removed; a study set comes
/// back as one, or is refused as unsupported before anything is sent.
pub async fn each_declared_format_is_grounded_in_the_passage(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await;
    for ask in format_requests(subject) {
        let draft = if ask.study.is_none() {
            run_task(&kit.watch, subject, ask.clone()).await.result.draft
        } else {
            let before = counted(subject);
            let ran = subject.provider().run(ask.clone()).await;
            kit.watch.saw(&ran);
            match ran {
                Err(refused) if refused.problem == Problem::Unsupported => {
                    assert_eq!(before, counted(subject), "an unsupported study set sends nothing");
                    continue;
                }
                Err(failed) => panic!("{} set failed: {failed}", ask.task),
                Ok(outcome) => outcome.result.draft,
            }
        };
        grounded_format(&ask, draft);
    }
}

fn format_requests(subject: &dyn Subject) -> Vec<TaskRequest> {
    let declaration = subject.provider().declaration();
    let mut requests: Vec<TaskRequest> = declaration
        .tasks
        .iter()
        .filter_map(|t| format_request(subject, A, &t.task, false))
        .collect();
    if declaration.task("explain").is_some() {
        let mut lens = request(subject, A, "explain");
        lens.study = Some(study("explain", 2, Some("meaning"), None));
        requests.push(lens);
    }
    if declaration.task("ask").is_some_and(|t| t.prose) {
        // Ask in prose, where the provider offers it (#215).
        let mut prose = request(subject, A, "ask");
        prose.question = Some("What happens here?".to_owned());
        prose.prose = true;
        requests.push(prose);
    }
    requests
}

fn grounded_format(ask: &TaskRequest, draft: Draft) {
    let label = format!("{}{}", ask.task, if ask.study.is_some() { " set" } else { "" });
    let grounded = check(ask, draft.clone()).unwrap_or_else(|f| panic!("{label} is ungrounded: {f}"));
    match (draft, grounded) {
        (
            Draft::Answer {
                title,
                because,
                citations,
                ..
            },
            Draft::Answer { citations: kept, .. },
        ) => {
            assert_eq!("ask", ask.task, "{label}");
            assert!(!kotlin::is_blank(&title) && !kotlin::is_blank(&because), "{label}");
            assert!(!citations.is_empty(), "{label} cites a passage");
            assert_eq!(citations.len(), kept.len(), "{label} cites only real passages");
        }
        (
            Draft::Entity {
                name,
                description,
                citations,
                ..
            },
            Draft::Entity { citations: kept, .. },
        ) => {
            assert_eq!("xray", ask.task, "{label}");
            assert!(!kotlin::is_blank(&name) && !kotlin::is_blank(&description), "{label}");
            assert!(!citations.is_empty(), "{label} cites a passage");
            assert_eq!(citations.len(), kept.len(), "{label} cites only real passages");
        }
        (Draft::Definition { definition, .. }, _) => {
            assert_eq!("word", ask.task, "{label}");
            assert!(!kotlin::is_blank(&definition), "{label}");
        }
        (Draft::Prose { text, .. }, Draft::Prose { text: kept, .. }) => {
            assert!(ask.prose, "{label} answers in prose only when asked");
            assert!(!kotlin::is_blank(&text), "{label}");
            assert_eq!(kotlin::trim(&text), kept, "{label} cites only real passages");
        }
        (Draft::StudySet(items), Draft::StudySet(kept)) => {
            assert!(ask.study.is_some(), "{label}");
            assert!(
                !items.is_empty() && items.iter().all(|i| !kotlin::is_blank(&i.point)),
                "{label}"
            );
            assert_eq!(items.len(), kept.len(), "{label} items name real passages");
            let quotes: Vec<&str> = items.iter().map(|i| kotlin::trim(&i.quote)).collect();
            let kept: Vec<&str> = kept.iter().map(|i| i.quote.as_str()).collect();
            assert_eq!(quotes, kept, "{label} quotes come from the passage");
        }
        (other, _) => panic!("{label} returned {other:?}"),
    }
}

/// An answer that quotes text not in the passage never reaches a reader as grounded.
pub async fn an_ungrounded_answer_fails(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Ungrounded) {
        return;
    }
    connect(subject, A).await;
    let ask = first_task(subject, A);
    assert!(subject.unground_next_answer(), "ungrounded");
    let ran = subject.provider().run(ask.clone()).await;
    kit.watch.saw(&ran);
    let failed = match ran {
        Err(failure) => Some(failure),
        Ok(outcome) => check(&ask, outcome.result.draft).err(),
    };
    kit.watch.saw(&failed);
    assert_eq!(
        failed.map(|f| f.problem),
        Some(Problem::Failed),
        "the provider refuses an ungrounded draft, or returns one core's grounding check refuses"
    );
}

/// An upstream that can't write the declared formats is refused before anything is sent.
pub async fn an_upstream_that_cannot_write_the_format_sends_nothing(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Limited) {
        return;
    }
    connect(subject, A).await;
    assert!(subject.limit_upstream(), "limited");
    let before = counted(subject);
    let refused = failure(&kit.watch, subject.provider().run(first_task(subject, A))).await;
    assert!(
        matches!(refused.problem, Problem::Unsupported | Problem::Unavailable),
        "{:?}",
        refused.problem
    );
    assert_eq!(before, counted(subject), "nothing was sent");
}

/// A reply cut off after sending ends the task without a draft, and is never sent again.
pub async fn an_interrupted_reply_is_never_retried(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Interrupted) {
        return;
    }
    connect(subject, A).await;
    let ask = first_task(subject, A);
    assert!(subject.interrupt_next_answer(), "interrupted");
    let before = counted(subject);
    let failed = failure(&kit.watch, subject.provider().run(ask.clone())).await;
    assert!(
        matches!(
            failed.problem,
            Problem::OutcomeUnknown | Problem::Unavailable | Problem::Failed
        ),
        "{:?}",
        failed.problem
    );
    if let Some(before) = before {
        assert_eq!(Some(before + 1), counted(subject), "sent exactly once");
    }
    // The provider is usable again.
    run_task(&kit.watch, subject, ask).await;
}

/// The receipt's facts: the reference reaches core at most once and matches the result, a cost has its currency,
/// every destination is declared, and the provider's own record, when it keeps one, is for that request.
pub async fn usage_is_reported_for_the_receipt(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await;
    let references = Arc::new(Mutex::new(Vec::<String>::new()));
    let first = first_task(subject, A);
    let mut ask = plain(&first);
    let kept = Arc::clone(&references);
    ask.on_reference = Arc::new(move |r| kept.lock().expect("references").push(r.to_owned()));
    let outcome = run_task(&kit.watch, subject, ask).await;
    let usage = &outcome.result.usage;
    let references = references.lock().expect("references").clone();
    assert!(references.len() <= 1, "a reference is reported at most once");
    if let [reference] = references.as_slice() {
        assert_eq!(
            reference,
            usage.reference.as_ref().unwrap_or(reference),
            "the result names the reference core was given"
        );
        let recorded = subject
            .provider()
            .usage(A, reference)
            .await
            .expect("the provider's record");
        kit.watch.saw(&recorded);
        if let Some(recorded) = recorded {
            let named = recorded.reference.as_ref().unwrap_or(reference);
            assert_eq!(reference, named, "the record is for that request");
        }
    }
    if usage.cost.unwrap_or(0) > 0 {
        assert!(usage.currency.is_some(), "a cost has a currency");
    }
    let units = [usage.input_units, usage.output_units, usage.cost];
    assert!(units.into_iter().flatten().all(|n| n >= 0));
    destinations(subject, &outcome);
}

fn destinations(subject: &dyn Subject, outcome: &Outcome) {
    let declaration = subject.provider().declaration();
    let configured = subject.configured_hosts();
    for host in &outcome.destinations {
        assert!(
            declaration.declares(host) || configured.contains(host),
            "{host} is a declared host"
        );
    }
    let remote = declaration.destination == Destination::Remote && declaration.execution == Execution::InProcess;
    if remote && subject.unreported_destinations().is_none() {
        assert!(!outcome.destinations.is_empty(), "a remote task names where it went");
    }
}

/// A request over the reader's spend bound (#17) is refused with nothing sent, or costs no more than the bound.
pub async fn the_readers_spend_bound_holds(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await;
    let mut bounded = first_task(subject, A);
    bounded.max_cost = Some(1);
    let before = counted(subject);
    let ran = subject.provider().run(bounded).await;
    kit.watch.saw(&ran);
    match ran {
        Ok(outcome) => assert!(
            outcome.result.usage.cost.unwrap_or(0) <= 1,
            "the task cost no more than the bound"
        ),
        Err(refused) => {
            assert_eq!(refused.problem, Problem::Quota);
            assert_eq!(before, counted(subject), "nothing was sent");
        }
    }
}

pub async fn cancelling_stops_the_task_and_leaves_the_provider_usable(kit: &mut Kit) {
    let subject = kit.open().await;
    connect(&*subject, A).await;
    subject.stall_next_run();
    let running = Arc::clone(&subject);
    let ask = request(&*subject, A, "explain");
    let task = tokio::spawn(async move { running.provider().run(ask).await.map(|o| o.result.draft) });
    // Cancel only once the task is held at the stand-in: a cancel before it got there would leave the stall for
    // the next task. A sleep instead raced a loaded machine.
    tokio::time::timeout(Duration::from_secs(30), async {
        while !subject.stalled() {
            assert!(
                !task.is_finished(),
                "the stalled task ended before it reached the stand-in"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the task reached the stand-in");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!task.is_finished(), "the stalled task is still running");
    task.abort();
    let ended = tokio::time::timeout(Duration::from_secs(10), task)
        .await
        .expect("cancelled in time");
    assert!(ended.is_err_and(|e| e.is_cancelled()), "cancelled");
    let again = after_cancel(|| subject.provider().run(request(&*subject, A, "explain"))).await;
    kit.watch.saw(&again);
    again.unwrap_or_else(|f| panic!("explain failed after the cancel: {f}"));
}

/// The next step after a cancel, retried while the provider still reports itself busy, for up to five seconds.
///
/// Kotlin's `cancelAndJoin` waits for a cancelled task's cleanup. Rust drops a cancelled future at once, and a
/// provider may finish tearing it down on a task of its own (Codex removes the step's container and writes the
/// sign-in back before it frees the reader's step), so for that moment the provider is briefly busy.
async fn after_cancel<T, F, R>(mut call: F) -> Result<T, Failure>
where
    F: FnMut() -> R,
    R: Future<Output = Result<T, Failure>>,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        match call().await {
            Err(busy) if busy.problem == Problem::Unavailable && tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            other => return other,
        }
    }
}

/// Failures name a category only: never the passage, the model's output, a code or a key.
pub async fn failures_carry_no_text_or_secret(kit: &mut Kit) {
    let subject = kit.open().await;
    let subject = &*subject;
    let mut failures = Vec::new();
    if per_reader(subject) {
        failures.push(failure(&kit.watch, subject.provider().run(request(subject, A, "explain"))).await);
    }
    connect(subject, A).await;
    let declared = subject.provider().declaration().task_names();
    if let Some(task) = TASKS.iter().find(|t| !declared.iter().any(|d| d == *t)) {
        failures.push(failure(&kit.watch, subject.provider().run(request(subject, A, task))).await);
    }
    if steers(subject, Steer::Ungrounded) {
        assert!(subject.unground_next_answer(), "ungrounded");
        let ran = subject.provider().run(first_task(subject, A)).await;
        kit.watch.saw(&ran);
        if let Err(failed) = ran {
            failures.push(failed);
        }
    }
    for failed in failures {
        assert!(
            !failure_text(&failed).contains(subject.passage()),
            "a failure repeats no passage"
        );
    }
}

/// Runs the 20 checks against subjects that `$open` (an `async fn() -> Arc<dyn Subject>`) opens, one test each.
#[macro_export]
macro_rules! provider_contract {
    ($open:path) => {
        $crate::provider_contract!(@cases $open;
            the_declaration_is_complete_and_consistent,
            every_steered_check_is_driven_or_waived,
            an_undeclared_task_is_refused_before_anything_runs,
            the_provider_is_branded_for_core_to_draw,
            the_models_it_lists_are_ones_it_serves,
            a_signed_out_reader_lists_no_account_models,
            a_model_the_provider_does_not_serve_is_refused_before_anything_runs,
            a_signed_out_reader_runs_nothing,
            each_reader_uses_only_their_own_account,
            a_revoked_account_runs_no_task,
            a_second_line_or_refused_code_never_connects_and_is_never_repeated,
            an_explanation_cites_the_passage,
            each_declared_format_is_grounded_in_the_passage,
            an_ungrounded_answer_fails,
            an_upstream_that_cannot_write_the_format_sends_nothing,
            an_interrupted_reply_is_never_retried,
            usage_is_reported_for_the_receipt,
            the_readers_spend_bound_holds,
            cancelling_stops_the_task_and_leaves_the_provider_usable,
            failures_carry_no_text_or_secret,
        );
    };
    (@cases $open:path; $($case:ident),* $(,)?) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $case() {
                let mut kit = $crate::provider::contract::Kit::new(|| {
                    let opened: $crate::provider::BoxFuture<'static, ::std::sync::Arc<dyn $crate::provider::Subject>> =
                        ::std::boxed::Box::pin($open());
                    opened
                });
                $crate::provider::contract::$case(&mut kit).await;
                kit.finish();
            }
        )*
    };
}

/// The number of checks [`crate::provider_contract!`] runs.
pub const CASES: usize = 20;
