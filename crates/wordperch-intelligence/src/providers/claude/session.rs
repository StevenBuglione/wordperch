//! Every Claude program for one reader, each run separate (Kotlin `ClaudeSession`, `ClaudeSignIn`, `ClaudeExplain`,
//! `Run` and `Transcript`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::AsyncReadExt as _;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::containers::{
    ClaudeRun, Program, WORKING_DIRECTORY, explain_arguments, sign_in_arguments, sign_out_arguments, status_arguments,
};
use super::stream::{self, valid_authorize_url, valid_code};
use super::{ClaudeAccount, ClaudeFailure, ClaudeModel, ClaudeProblem, Times};
use crate::providers::codex::Answer;
use crate::providers::lines::Lines;

/// The most Claude may print for one run.
const LIMIT: usize = 1 << 20;

/// One bounded run of `arguments`, `input` on standard input. Returns what Claude printed and its working folder.
/// A dropped call kills the container.
pub async fn exec(
    program: &Program,
    arguments: &[String],
    input: Option<&str>,
    limit: Duration,
    cancelled: Option<&AtomicBool>,
) -> Result<(String, &'static str), ClaudeFailure> {
    let stopped = || cancelled.is_some_and(|c| c.load(Ordering::SeqCst));
    if stopped() {
        return Err(ClaudeFailure::new(ClaudeProblem::Cancelled));
    }
    let run = program.start(arguments).await?;
    let process = run.process();
    let output = process.stdout().map(|stdout| tokio::spawn(bounded(stdout)));
    if let Some(stderr) = process.stderr() {
        tokio::spawn(crate::providers::lines::all(stderr, 0));
    }
    if let Some(input) = input {
        let _ = process.write(input.as_bytes()).await;
    }
    process.close_input().await;
    if tokio::time::timeout(limit, run.wait()).await.is_err() {
        run.close().await;
        let problem = if stopped() {
            ClaudeProblem::Cancelled
        } else {
            ClaudeProblem::Timeout
        };
        return Err(ClaudeFailure::new(problem));
    }
    if stopped() {
        return Err(ClaudeFailure::new(ClaudeProblem::Cancelled));
    }
    let printed = match output {
        Some(output) => tokio::time::timeout(Duration::from_secs(5), output)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(Err(ClaudeFailure::new(ClaudeProblem::Response)))?,
        None => String::new(),
    };
    run.close().await;
    Ok((printed, WORKING_DIRECTORY))
}

async fn bounded(stdout: tokio::io::DuplexStream) -> Result<String, ClaudeFailure> {
    let mut bytes = Vec::new();
    let _ = stdout.take(LIMIT as u64 + 1).read_to_end(&mut bytes).await;
    if bytes.len() > LIMIT {
        return Err(ClaudeFailure::new(ClaudeProblem::Response));
    }
    String::from_utf8(bytes).map_err(|_| ClaudeFailure::new(ClaudeProblem::Response))
}

/// The account category only. The status output may name the account, so nothing else leaves this function.
pub async fn account(program: &Program, times: &Times) -> Result<ClaudeAccount, ClaudeFailure> {
    let (reply, _) = exec(program, &status_arguments(), None, times.status, None).await?;
    stream::account(&reply).ok_or_else(|| ClaudeFailure::new(ClaudeProblem::Account))
}

/// Claude's own sign-out, then a fresh status check. Anything but signed out is unconfirmed.
pub async fn sign_out(program: &Program, times: &Times) -> Result<ClaudeAccount, ClaudeFailure> {
    exec(program, &sign_out_arguments(), None, times.sign_out, None).await?;
    account(program, times).await
}

/// One explanation of one approved passage, sent on standard input, after checking the account is a Claude plan.
pub async fn explain(
    program: &Program,
    times: &Times,
    model: ClaudeModel,
    passage: &str,
    cancelled: &AtomicBool,
) -> Result<Answer, ClaudeFailure> {
    match account(program, times).await? {
        ClaudeAccount::Plan => {}
        ClaudeAccount::SignedOut => return Err(ClaudeFailure::new(ClaudeProblem::SignedOut)),
        ClaudeAccount::Other => return Err(ClaudeFailure::new(ClaudeProblem::Account)),
    }
    let arguments = explain_arguments(model);
    let (output, work) = exec(program, &arguments, Some(passage), times.explain, Some(cancelled)).await?;
    stream::answer(&output, passage, &program.version, model, work)
}

/// The last few lines Claude printed during sign-in, for the failure reason, each redacted.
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

    /// What Claude said, once its output has been read to the end (for up to five seconds in all).
    pub async fn said_once_read(&self) -> String {
        let reads: Vec<JoinHandle<()>> =
            std::mem::take(&mut *self.reads.lock().unwrap_or_else(PoisonError::into_inner));
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            for read in reads {
                let _ = read.await;
            }
        })
        .await;
        self.said()
    }
}

/// Anthropic's own sign-in without a terminal: Claude prints its authorization address, the reader opens it on their
/// own device, and the one-time code Claude's page shows is passed once to this process's standard input. The
/// address and code are never stored or logged.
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
    /// Starts Claude's own `claude auth login` and waits for its address.
    pub async fn start(program: &Program, times: &Times) -> Result<Self, ClaudeFailure> {
        let run = program.start(&sign_in_arguments()).await?;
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

    /// Sends `code` to Claude once. A code not in Claude's format never reaches Claude and keeps the sign-in.
    pub async fn submit(&self, code: &str) -> Result<ClaudeAccount, ClaudeFailure> {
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

/// Keeps reading standard output so the process never blocks. Only the first valid address is kept; other lines
/// are kept redacted, for the reason a sign-in failed.
async fn addresses(stdout: tokio::io::DuplexStream, found: oneshot::Sender<String>, transcript: Arc<Transcript>) {
    let mut found = Some(found);
    let mut lines = Lines::new(stdout);
    let mut total = 0;
    while let Ok(Some(line)) = lines.next().await {
        total += wordperch_domain::kotlin::utf16_len(&line);
        if total > LIMIT {
            break;
        }
        let trimmed = wordperch_domain::kotlin::trim(&line);
        let candidate = trimmed.rsplit(' ').next().unwrap_or(trimmed);
        if found.is_some() && valid_authorize_url(candidate) {
            if let Some(found) = found.take() {
                let _ = found.send(candidate.to_owned());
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
        total += wordperch_domain::kotlin::utf16_len(&line);
        if total <= LIMIT {
            transcript.add(&line);
        }
    }
}
