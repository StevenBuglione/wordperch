use std::fmt::Debug;
use std::future::Future;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use regex::Regex;
use wordperch_core::utf16;
use wordperch_intelligence_api::providers::task::StudySpec;

use super::{
    AccountStatus, BoxFuture, Failure, Outcome, Problem, SecretWatch, SignInMethod, Steer, Subject, TaskRequest,
};
use crate::expected::Expected;

mod accounts;
mod answers;

pub use accounts::{
    a_model_the_provider_does_not_serve_is_refused_before_anything_runs, a_revoked_account_runs_no_task,
    a_second_line_or_refused_code_never_connects_and_is_never_repeated, a_signed_out_reader_lists_no_account_models,
    a_signed_out_reader_runs_nothing, an_undeclared_task_is_refused_before_anything_runs,
    each_reader_uses_only_their_own_account, every_steered_check_is_driven_or_waived,
    the_declaration_is_complete_and_consistent, the_models_it_lists_are_ones_it_serves,
    the_provider_is_branded_for_core_to_draw,
};
pub use answers::{
    an_explanation_cites_the_passage, an_interrupted_reply_is_never_retried, an_ungrounded_answer_fails,
    an_upstream_that_cannot_write_the_format_sends_nothing, cancelling_stops_the_task_and_leaves_the_provider_usable,
    each_declared_format_is_grounded_in_the_passage, failures_carry_no_text_or_secret, the_readers_spend_bound_holds,
    usage_is_reported_for_the_receipt,
};

pub type Open = Box<dyn Fn() -> BoxFuture<'static, Arc<dyn Subject>> + Send + Sync>;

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

async fn failure<T: Debug>(
    watch: &SecretWatch,
    call: impl Future<Output = Result<T, Failure>>,
) -> anyhow::Result<Failure> {
    match call.await {
        Err(failure) => {
            watch.saw(&failure);
            Ok(failure)
        }
        Ok(value) => anyhow::bail!("expected a failure, got {value:?}"),
    }
}

async fn run_task(watch: &SecretWatch, subject: &dyn Subject, request: TaskRequest) -> anyhow::Result<Outcome> {
    let task = request.task.clone();
    let outcome = subject.provider().run(request).await;
    watch.saw(&outcome);
    outcome.map_err(|f| anyhow::anyhow!("{task} failed: {f}"))
}

async fn connect(subject: &dyn Subject, reader: &str) -> anyhow::Result<()> {
    let Some(accounts) = subject.provider().accounts() else {
        return Ok(());
    };
    let sign_in = accounts.begin_sign_in(reader).await.expected("a sign-in starts")?;
    assert!(
        sign_in.authorize_url().starts_with("https://"),
        "sign-in opens the provider's own https page"
    );
    let code = if device_code(subject) {
        assert!(
            sign_in.user_code().is_some_and(|c| !utf16::is_blank(c)),
            "a device sign-in shows a code"
        );
        String::new()
    } else {
        assert_eq!(sign_in.user_code(), None);
        subject.good_code().expected("a stand-in code")?
    };
    let prepared = sign_in.prepare(&code).expected("the code's shape is accepted")?;
    assert_eq!(
        sign_in.submit(prepared).await.expected("connected")?,
        AccountStatus::Connected
    );
    Ok(())
}

static SUBJECT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new("[A-Z][a-z]+").ok());
static WORD: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new("[a-z]{4,}").ok());

fn study(mode: &str, count: i32, lens: Option<&str>, depth: Option<&str>) -> StudySpec {
    StudySpec {
        mode: mode.to_owned(),
        count,
        lens: lens.map(str::to_owned),
        depth: depth.map(str::to_owned),
        focus: Vec::new(),
    }
}

fn format_request(subject: &dyn Subject, reader: &str, task: &str, single: bool) -> Option<TaskRequest> {
    let passage = subject.passage();
    let named = SUBJECT
        .as_ref()
        .and_then(|pattern| pattern.find(passage))
        .map_or("it", |m| m.as_str())
        .to_owned();
    let word = WORD.as_ref().and_then(|pattern| pattern.find(passage)).map_or_else(
        || utf16::trim(passage).split(' ').next().unwrap_or_default().to_owned(),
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

fn first_task(subject: &dyn Subject, reader: &str) -> anyhow::Result<TaskRequest> {
    let tasks = subject.provider().declaration().task_names();
    tasks
        .iter()
        .find_map(|t| format_request(subject, reader, t, true))
        .expected("a task with a draft")
}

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
                $crate::provider::contract::$case(&mut kit).await.unwrap();
                kit.finish();
            }
        )*
    };
}

pub const CASES: usize = 20;
