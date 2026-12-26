use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use wordperch_agents::recipes::document::compare_versions;
use wordperch_harness_api::{AccountState, Allowance, Launch, Task, Values};

use super::checks::{Check, Looking};
use super::containers::{ClaudeRun, Program, Step, schema, sign_in_arguments, sign_out_arguments};
use super::stream::{self, valid_authorize_url, valid_code};
use super::{ClaudeFailure, ClaudeProblem, Times};
use crate::codex::{Answer, INSTRUCTIONS, passage_answer};
use crate::desk::Connected;
use crate::harness::{self, Listener, Quiet};
use crate::lines::Lines;

const LIMIT: usize = 1 << 20;
const THINKING_TEXT: [&str; 2] = ["--thinking-display", "summarized"];
const THINKING_TEXT_SINCE: &str = "2.1.312";

fn told(failure: &wordperch_harness_api::Failure) -> ClaudeFailure {
    use wordperch_harness_api::Problem;
    let problem = match failure.problem {
        Problem::SignedOut => ClaudeProblem::SignedOut,
        Problem::Account | Problem::Credit | Problem::Quota => ClaudeProblem::Account,
        Problem::Cancelled => ClaudeProblem::Cancelled,
        Problem::OutcomeUnknown => ClaudeProblem::Timeout,
        Problem::NotAllowed => ClaudeProblem::Isolation,
        Problem::Unavailable => ClaudeProblem::Sandbox,
        Problem::Failed | Problem::Unsupported => ClaudeProblem::Response,
    };
    let detail = failure.detail.as_deref().unwrap_or("did not answer");
    ClaudeFailure::with(problem, format!("Claude {detail}"))
}

fn arguments(launch: Option<&Launch>, values: Values<'_>) -> Result<Vec<String>, ClaudeFailure> {
    let filled = launch.and_then(|launch| launch.arguments(values));
    filled.ok_or_else(|| ClaudeFailure::with(ClaudeProblem::Sandbox, "Claude can't be started this way"))
}

fn asking_for_thinking(mut arguments: Vec<String>, version: &str) -> Vec<String> {
    let [option, value] = THINKING_TEXT;
    let knows = compare_versions(version, THINKING_TEXT_SINCE).is_ge();
    if knows && !arguments.iter().any(|argument| argument == option) {
        arguments.extend([option.to_owned(), value.to_owned()]);
    }
    arguments
}

fn driven(program: &Program, run: &ClaudeRun) -> harness::Program {
    harness::Program {
        process: Arc::clone(run.process()),
        secrets: Vec::new(),
        version: program.version.clone(),
    }
}

async fn finish<T>(
    run: &ClaudeRun,
    limit: Duration,
    result: Result<T, wordperch_harness_api::Failure>,
) -> Result<T, ClaudeFailure> {
    if result.is_ok() {
        drop(tokio::time::timeout(limit, run.wait()).await);
    }
    run.close().await;
    result.map_err(|failure| told(&failure))
}

pub async fn account(program: &Program, times: &Times) -> Result<AccountState, ClaudeFailure> {
    let arguments = arguments(program.harness.spec.account.as_ref(), Values::default())?;
    let check = begun(program);
    let run = program.start(Step::Status, &arguments).await?;
    seen(program, check, &run, times.status).await
}

fn begun(program: &Program) -> Option<Check> {
    program
        .known()
        .map(|known| known.begin(&program.sha256, &program.plugin()))
}

async fn seen(
    program: &Program,
    check: Option<Check>,
    run: &ClaudeRun,
    limit: Duration,
) -> Result<AccountState, ClaudeFailure> {
    let state = harness::account(&program.harness, driven(program, run), limit).await;
    let state = finish(run, limit, state).await;
    match (program.known().zip(check), &state) {
        (Some((known, check)), Ok(AccountState::Connected)) => known.keep(check),
        (Some((known, _)), _) => known.forget(),
        (None, _) => {}
    }
    state
}

fn known_to_be_connected(program: &Program) -> bool {
    let known = program.known();
    known.is_some_and(|known| known.connected(&program.sha256, &program.plugin()))
}

pub(super) async fn look_early(program: &Program, times: &Times, looking: &Looking) {
    if known_to_be_connected(program) {
        return;
    }
    if let Err(problem) = looked_early(program, times, looking).await {
        tracing::debug!(%problem, "Claude's sign-in could not be checked early");
    }
}

async fn looked_early(program: &Program, times: &Times, looking: &Looking) -> Result<(), ClaudeFailure> {
    let arguments = arguments(program.harness.spec.account.as_ref(), Values::default())?;
    let check = begun(program);
    let run = program.start(Step::EarlyStatus, &arguments).await?;
    let given_up = tokio::select! {
        biased;
        () = looking.given_up() => true,
        state = seen(program, check, &run, times.early) => {
            state?;
            false
        }
    };
    if given_up {
        run.close().await;
    }
    Ok(())
}

async fn looked_connected(program: &Program, times: &Times) -> Result<(), ClaudeFailure> {
    match account(program, times).await? {
        AccountState::Connected => Ok(()),
        AccountState::SignedOut => Err(ClaudeFailure::new(ClaudeProblem::SignedOut)),
        AccountState::OtherAccount => Err(ClaudeFailure::new(ClaudeProblem::Account)),
    }
}

async fn connected(program: &Program, times: &Times) -> Result<bool, ClaudeFailure> {
    let kept = known_to_be_connected(program);
    if !kept {
        if let Some(known) = program.known() {
            known.give_up_looking();
        }
        looked_connected(program, times).await?;
    }
    Ok(kept)
}

pub async fn sign_out(program: &Program, times: &Times) -> Result<AccountState, ClaudeFailure> {
    let run = program.start(Step::SignOut, &sign_out_arguments()).await?;
    super::containers::drain(run.process());
    run.process().close_input().await;
    let left = tokio::time::timeout(times.sign_out, run.wait()).await;
    run.close().await;
    left.map_err(|_| ClaudeFailure::new(ClaudeProblem::Timeout))?;
    account(program, times).await
}

#[derive(Debug, Clone)]
pub struct Asked {
    pub name: String,
    pub instructions: String,
    pub prompt: String,
    pub schema: String,
    pub desk: Arc<Connected>,
    pub limit: Duration,
}

pub async fn answer(
    program: &Program,
    times: &Times,
    model: &str,
    asked: Asked,
    listener: &dyn Listener,
) -> Result<harness::Answer, ClaudeFailure> {
    let kept = connected(program, times).await?;
    let answered = asked_of(program, model, asked, listener).await;
    let Err(problem) = answered else {
        return answered;
    };
    if let Some(known) = program.known() {
        known.forget();
    }
    if kept && problem.problem != ClaudeProblem::Cancelled {
        looked_connected(program, times).await?;
    }
    Err(problem)
}

async fn asked_of(
    program: &Program,
    model: &str,
    asked: Asked,
    listener: &dyn Listener,
) -> Result<harness::Answer, ClaudeFailure> {
    let values = Values {
        model: Some(model),
        instructions: Some(&asked.instructions),
        schema: Some(&asked.schema),
        voice: None,
        tools: Some(asked.desk.server()),
    };
    let arguments = asking_for_thinking(arguments(program.harness.spec.task.as_ref(), values)?, &program.version);
    let task = Task {
        name: asked.name,
        instructions: asked.instructions,
        prompt: asked.prompt,
        schema: Some(asked.schema),
        model: Some(model.to_owned()),
        program_version: program.version.clone(),
        tools: asked.desk.tools.clone(),
        ..Task::default()
    };
    let run = program
        .reaching(&asked.desk.address)
        .start(Step::Answer, &arguments)
        .await?;
    let answered = harness::answer(&program.harness, driven(program, &run), task, asked.limit, listener).await;
    finish(&run, asked.limit, answered).await
}

pub async fn explain(
    program: &Program,
    times: &Times,
    model: &str,
    passage: &str,
    desk: Arc<Connected>,
) -> Result<(Answer, Option<Allowance>), ClaudeFailure> {
    let asked = Asked {
        name: "explain".into(),
        instructions: INSTRUCTIONS.into(),
        prompt: passage.into(),
        schema: schema(),
        desk,
        limit: times.answer,
    };
    let answered = answer(program, times, model, asked, &Quiet).await?;
    let answer = passage_answer(&answered.text, passage);
    let answer = answer.ok_or_else(|| ClaudeFailure::new(ClaudeProblem::Evidence))?;
    Ok((answer, answered.allowance))
}

#[derive(Default)]
pub struct Transcript {
    lines: Mutex<VecDeque<String>>,
    reads: Mutex<Vec<JoinHandle<()>>>,
}

impl std::fmt::Debug for Transcript {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Transcript(redacted)")
    }
}

impl Transcript {
    pub fn add(&self, raw: &str) {
        let line = stream::redact(raw);
        if line.is_empty() || line.starts_with("Paste code here") {
            return;
        }
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.push_back(line);
        while lines.len() > 3 {
            lines.pop_front();
        }
    }

    pub fn said(&self) -> String {
        let lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        if lines.is_empty() {
            String::new()
        } else {
            format!(
                ". Claude said: {}",
                lines.iter().cloned().collect::<Vec<_>>().join(" / ")
            )
        }
    }

    pub async fn said_once_read(&self) -> String {
        let reads: Vec<JoinHandle<()>> =
            std::mem::take(&mut *self.reads.lock().unwrap_or_else(PoisonError::into_inner));
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            for read in reads {
                drop(read.await);
            }
        })
        .await;
        self.said()
    }
}

pub struct ClaudeSignIn {
    program: Program,
    times: Times,
    run: ClaudeRun,
    pub authorize_url: String,
    transcript: Arc<Transcript>,
    used: AtomicBool,
}

impl std::fmt::Debug for ClaudeSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClaudeSignIn(redacted)")
    }
}

impl ClaudeSignIn {
    pub async fn start(program: &Program, times: &Times) -> Result<Self, ClaudeFailure> {
        let run = program.start(Step::SignIn, &sign_in_arguments()).await?;
        let transcript = Arc::new(Transcript::default());
        let (found, address) = oneshot::channel::<String>();
        let mut reads = Vec::new();
        if let Some(stdout) = run.process().stdout() {
            reads.push(tokio::spawn(addresses(stdout, found, Arc::clone(&transcript))));
        }
        if let Some(stderr) = run.process().stderr() {
            reads.push(tokio::spawn(errors(stderr, Arc::clone(&transcript))));
        }
        *transcript.reads.lock().unwrap_or_else(PoisonError::into_inner) = reads;
        let seconds = times.address.as_secs();
        let Ok(Ok(url)) = tokio::time::timeout(times.address, address).await else {
            run.close().await;
            let said = transcript.said_once_read().await;
            return Err(ClaudeFailure::with(
                ClaudeProblem::SignIn,
                format!("Claude printed no claude.ai sign-in address within {seconds} s{said}"),
            ));
        };
        Ok(Self {
            program: program.clone(),
            times: *times,
            run,
            authorize_url: url,
            transcript,
            used: AtomicBool::new(false),
        })
    }

    pub async fn submit(&self, code: &str) -> Result<AccountState, ClaudeFailure> {
        if !valid_code(code) {
            return Err(ClaudeFailure::with(
                ClaudeProblem::SignIn,
                format!("The code is not in Claude's format: {}", stream::describe_code(code)),
            ));
        }
        if self.used.swap(true, Ordering::SeqCst) {
            return Err(ClaudeFailure::with(
                ClaudeProblem::SignIn,
                "This sign-in was already used",
            ));
        }
        let sent = self.send(code).await;
        self.run.close().await;
        sent?;
        account(&self.program, &self.times).await
    }

    async fn send(&self, code: &str) -> Result<(), ClaudeFailure> {
        let process = self.run.process();
        if let Some(code) = process.exit_value() {
            let said = self.transcript.said_once_read().await;
            return Err(ClaudeFailure::with(
                ClaudeProblem::SignIn,
                format!("Claude stopped (exit {code}) before the code arrived{said}"),
            ));
        }
        let line = zeroize::Zeroizing::new(format!("{code}\n"));
        process
            .write(line.as_bytes())
            .await
            .map_err(|_| ClaudeFailure::new(ClaudeProblem::SignIn))?;
        process.close_input().await;
        let seconds = self.times.submit.as_secs();
        let Ok(exit) = tokio::time::timeout(self.times.submit, self.run.wait()).await else {
            return Err(ClaudeFailure::with(
                ClaudeProblem::Timeout,
                format!("Claude did not finish within {seconds} s{}", self.transcript.said()),
            ));
        };
        if exit != 0 {
            let said = self.transcript.said_once_read().await;
            return Err(ClaudeFailure::with(
                ClaudeProblem::SignIn,
                format!("Claude exited with code {exit}{said}"),
            ));
        }
        Ok(())
    }

    pub fn cancel(&self) {
        self.used.store(true, Ordering::SeqCst);
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let process = Arc::clone(self.run.process());
            handle.spawn(async move { process.destroy().await });
        }
    }
}

async fn addresses(stdout: tokio::io::DuplexStream, found: oneshot::Sender<String>, transcript: Arc<Transcript>) {
    let mut found = Some(found);
    let mut lines = Lines::new(stdout);
    let mut total = 0;
    while let Ok(Some(line)) = lines.next().await {
        total += wordperch_core::utf16::utf16_len(&line);
        if total > LIMIT {
            break;
        }
        let trimmed = wordperch_core::utf16::trim(&line);
        let candidate = trimmed.rsplit(' ').next().unwrap_or(trimmed);
        if found.is_some() && valid_authorize_url(candidate) {
            if let Some(found) = found.take() {
                drop(found.send(candidate.to_owned()));
            }
        } else {
            transcript.add(&line);
        }
    }
}

async fn errors(stderr: tokio::io::DuplexStream, transcript: Arc<Transcript>) {
    let mut lines = Lines::new(stderr);
    let mut total = 0;
    while let Ok(Some(line)) = lines.next().await {
        total += wordperch_core::utf16::utf16_len(&line);
        if total <= LIMIT {
            transcript.add(&line);
        }
    }
}
