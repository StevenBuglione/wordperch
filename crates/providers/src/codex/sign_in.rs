use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{OwnedMutexGuard, watch};
use wordperch_agents::process::ContainerProcess;
use zeroize::Zeroizing;

use super::{
    CodexContainers, CodexFailure, CodexProblem, DevicePrompt, Inner, SETTING_OFF, compact, failure, lock,
    login_arguments, refusal, setting_off, sign_in_failure,
};
use crate::lines::Lines;
use crate::{AccountStatus, BoxFuture, Disconnection, Failure, Problem, SignIn};

struct Session {
    inner: Arc<Inner>,
    containers: CodexContainers,
    reader: String,
    process: Mutex<Option<Arc<ContainerProcess>>>,
    guard: Mutex<Option<OwnedMutexGuard<()>>>,
    output: Arc<Mutex<String>>,
    readers: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    ended: AtomicBool,
}

impl Session {
    async fn end(&self) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        let process = lock(&self.process).take();
        if let Some(process) = process {
            process.destroy().await;
        }
        drop(self.containers.remove_volume(&self.reader).await);
        lock(&self.guard).take();
    }

    fn output(&self) -> String {
        lock(&self.output).clone()
    }

    fn collect(&self, stream: Option<tokio::io::DuplexStream>) {
        let Some(stream) = stream else { return };
        let output = Arc::clone(&self.output);
        let reading = tokio::spawn(async move {
            let mut lines = Lines::new(stream);
            while let Ok(Some(line)) = lines.next().await {
                keep(&output, &line);
            }
        });
        lock(&self.readers).push(reading);
    }

    async fn drained(&self) {
        let readers: Vec<_> = lock(&self.readers).drain(..).collect();
        for reading in readers {
            drop(tokio::time::timeout(Duration::from_secs(1), reading).await);
        }
    }

    async fn prompt(&self) -> Result<DevicePrompt, CodexFailure> {
        let volume = self.containers.fresh_volume(&self.reader).await?;
        let started = self.containers.start(&volume, &login_arguments()).await.map(Arc::new);
        self.inner.noted("sign_in", &started);
        let process = started?;
        *lock(&self.process) = Some(Arc::clone(&process));
        process.close_input().await;
        self.collect(process.stdout());
        self.collect(process.stderr());
        let deadline = tokio::time::Instant::now() + self.inner.times.prompt;
        loop {
            if let Some(found) = super::stream::prompt(&self.output()) {
                return Ok(found);
            }
            let alive = process.is_alive();
            if !alive || tokio::time::Instant::now() > deadline {
                return self.ended(&process, alive).await;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn ended(&self, process: &ContainerProcess, alive: bool) -> Result<DevicePrompt, CodexFailure> {
        if !alive {
            self.drained().await;
            if let Some(found) = super::stream::prompt(&self.output()) {
                return Ok(found);
            }
        }
        if setting_off(&self.output()) {
            return Err(CodexFailure::new(CodexProblem::SignInSetting, SETTING_OFF));
        }
        let exit = process
            .exit_value()
            .map_or_else(|| "none".to_owned(), |c| c.to_string());
        Err(CodexFailure::new(
            CodexProblem::SignIn,
            format!("ChatGPT showed no device sign-in (exit {exit})"),
        ))
    }

    async fn complete(&self) -> Result<AccountStatus, CodexFailure> {
        let Some(process) = lock(&self.process).clone() else {
            return Err(CodexFailure::new(CodexProblem::SignIn, "the sign-in ended"));
        };
        let Ok(code) = tokio::time::timeout(self.inner.times.sign_in, process.wait()).await else {
            return Err(CodexFailure::new(CodexProblem::SignIn, "the device code expired"));
        };
        if code != 0 {
            self.drained().await;
            if setting_off(&self.output()) {
                return Err(CodexFailure::new(CodexProblem::SignInSetting, SETTING_OFF));
            }
            return Err(CodexFailure::new(
                CodexProblem::SignIn,
                format!("ChatGPT reported the sign-in failed (exit {code})"),
            ));
        }
        let auth = self
            .containers
            .read_auth(&self.reader)
            .await?
            .map(Zeroizing::new)
            .ok_or_else(|| CodexFailure::new(CodexProblem::SignIn, "ChatGPT left no sign-in"))?;
        if let Some(reason) = refusal(&auth) {
            return Err(CodexFailure::new(CodexProblem::SignIn, reason));
        }
        let compacted = compact(&auth)
            .map(Zeroizing::new)
            .ok_or_else(|| CodexFailure::new(CodexProblem::SignIn, "the sign-in file is not a JSON object"))?;
        self.inner
            .vault
            .link(&self.reader, compacted)
            .await
            .map_err(|reason| CodexFailure::new(CodexProblem::SignIn, reason))?;
        Ok(AccountStatus::Connected)
    }
}

struct DeviceSignIn {
    prompt: DevicePrompt,
    session: Arc<Session>,
    result: watch::Receiver<Option<Result<AccountStatus, Failure>>>,
    task: tokio::task::AbortHandle,
    cancelled: AtomicBool,
}

impl SignIn for DeviceSignIn {
    fn authorize_url(&self) -> &str {
        &self.prompt.url
    }

    fn domain(&self) -> &str {
        self.prompt.host()
    }

    fn user_code(&self) -> Option<&str> {
        Some(&self.prompt.code)
    }

    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        if wordperch_core::utf16::is_blank(pasted) {
            Ok(String::new())
        } else {
            Err(Failure::with(
                Problem::SignInCodeFormat,
                "nothing is pasted for this sign-in: type the code on OpenAI's page",
            ))
        }
    }

    fn submit(&self, _code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        let mut result = self.result.clone();
        Box::pin(async move {
            match result.wait_for(Option::is_some).await {
                Ok(done) => done.clone().unwrap_or(Err(Failure::new(Problem::Cancelled))),
                Err(_) => Err(Failure::new(Problem::Cancelled)),
            }
        })
    }

    fn finished(&self) -> Option<bool> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Some(false);
        }
        self.result.borrow().as_ref().map(Result::is_ok)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.task.abort();
        let session = Arc::clone(&self.session);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { session.end().await });
        }
    }
}

impl Inner {
    pub(super) async fn begin(self: Arc<Self>, reader: &str) -> Result<Box<dyn SignIn>, Failure> {
        let containers = self.pinned().await.map_err(|f| failure(&f))?;
        let guard = self.claim(reader).await?.guard;
        let session = Arc::new(Session {
            inner: Arc::clone(&self),
            containers,
            reader: reader.to_owned(),
            process: Mutex::default(),
            guard: Mutex::new(Some(guard)),
            output: Arc::default(),
            readers: Mutex::default(),
            ended: AtomicBool::new(false),
        });
        let prompt = match session.prompt().await {
            Ok(prompt) => prompt,
            Err(problem) => {
                session.end().await;
                return Err(sign_in_failure(&problem));
            }
        };
        let (done, result) = watch::channel(None);
        let finishing = Arc::clone(&session);
        let task = tokio::spawn(async move {
            let outcome = finishing.complete().await.map_err(|p| sign_in_failure(&p));
            finishing.end().await;
            drop(done.send(Some(outcome)));
        });
        Ok(Box::new(DeviceSignIn {
            prompt,
            session,
            result,
            task: task.abort_handle(),
            cancelled: AtomicBool::new(false),
        }))
    }

    pub(super) async fn disconnect(&self, reader: &str) -> Result<Disconnection, Failure> {
        self.leaving.ask(reader);
        let held = self
            .claim_within(reader, self.times.disconnect)
            .await
            .ok_or_else(|| Failure::with(Problem::Unavailable, "another ChatGPT step is running for this reader"))?;
        let kept = match &self.revoke {
            Some(_) => self.vault.reveal(reader).await.ok(),
            None => None,
        };
        let had = self.vault.remove(reader).await;
        if let Ok(containers) = self.pinned().await {
            drop(containers.remove_volume(reader).await);
        }
        let ended = match &self.revoke {
            _ if !had => Disconnection::Absent,
            None => Disconnection::Removed,
            Some(endpoint) => match kept {
                Some(sign_in) if super::revoke::confirmed(endpoint, &sign_in).await => Disconnection::Revoked,
                _ => Disconnection::Unresolved,
            },
        };
        drop(held);
        Ok(ended)
    }
}

fn keep(output: &Mutex<String>, line: &str) {
    let mut kept = lock(output);
    if kept.len() < 65536 {
        kept.push_str(line);
        kept.push('\n');
    }
}
