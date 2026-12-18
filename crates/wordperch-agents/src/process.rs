//! A started sandbox container seen as a process (Kotlin `ContainerProcess`): standard input goes to the container,
//! its multiplexed output is split back into standard output and standard error, and when it stops its exit code
//! is read and the container is removed. [`ContainerProcess::destroy`] kills and removes it at once;
//! [`ContainerProcess::stop`] lets its program end on its own first. The reader's volume is never removed here. Made only by [`crate::runtime::AgentRuntime`].

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bollard::container::LogOutput;
use futures_util::StreamExt as _;
use tokio::io::{AsyncWrite, AsyncWriteExt as _, DuplexStream};
use tokio::sync::{Mutex, watch};

use crate::engine::{Attached, Engine};

/// The exit code of a container that was killed, or whose end could not be read.
pub const KILLED: i64 = 137;
/// How much output waits unread before the container is held back, as with an operating-system pipe.
const PIPE: usize = 1 << 20;

pub struct ContainerProcess {
    pub container: String,
    engine: Engine,
    stdin: Mutex<Option<Pin<Box<dyn AsyncWrite + Send>>>>,
    stdout: std::sync::Mutex<Option<DuplexStream>>,
    stderr: std::sync::Mutex<Option<DuplexStream>>,
    exit: watch::Receiver<Option<i64>>,
    gone: Arc<AtomicBool>,
}

impl std::fmt::Debug for ContainerProcess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ContainerProcess")
    }
}

impl ContainerProcess {
    pub(crate) fn new(engine: Engine, container: String, attached: Attached) -> Self {
        let (out_write, out_read) = tokio::io::duplex(PIPE);
        let (err_write, err_read) = tokio::io::duplex(PIPE);
        let (exit_tx, exit) = watch::channel(None);
        let gone = Arc::new(AtomicBool::new(false));
        let process = Self {
            container: container.clone(),
            engine: engine.clone(),
            stdin: Mutex::new(Some(attached.input)),
            stdout: std::sync::Mutex::new(Some(out_read)),
            stderr: std::sync::Mutex::new(Some(err_read)),
            exit,
            gone: Arc::clone(&gone),
        };
        let mut output = attached.output;
        tokio::spawn(async move {
            let (mut out, mut err) = (Some(out_write), Some(err_write));
            while let Some(Ok(frame)) = output.next().await {
                // A side nobody reads any more is dropped; the other keeps flowing.
                let (target, bytes) = match frame {
                    LogOutput::StdOut { message } | LogOutput::Console { message } => (&mut out, message),
                    LogOutput::StdErr { message } => (&mut err, message),
                    LogOutput::StdIn { .. } => continue,
                };
                if let Some(pipe) = target
                    && pipe.write_all(&bytes).await.is_err()
                {
                    *target = None;
                }
            }
            drop((out, err));
            let code = wait(&engine, &container).await.unwrap_or(KILLED);
            remove(&engine, &container, &gone).await;
            let _ = exit_tx.send(Some(code));
        });
        process
    }

    /// Writes to the container's standard input.
    pub async fn write(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut stdin = self.stdin.lock().await;
        let input = stdin
            .as_mut()
            .ok_or_else(|| std::io::Error::other("standard input is closed"))?;
        input.write_all(bytes).await?;
        input.flush().await
    }

    /// Ends the container's standard input.
    pub async fn close_input(&self) {
        if let Some(mut input) = self.stdin.lock().await.take() {
            let _ = input.flush().await;
            let _ = input.shutdown().await;
        }
    }

    /// The container's standard output, once.
    pub fn stdout(&self) -> Option<DuplexStream> {
        self.stdout
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// The container's standard error, once.
    pub fn stderr(&self) -> Option<DuplexStream> {
        self.stderr
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// The exit code, once the container has stopped and been removed.
    pub async fn wait(&self) -> i64 {
        let mut exit = self.exit.clone();
        match exit.wait_for(Option::is_some).await {
            Ok(code) => code.unwrap_or(KILLED),
            Err(_) => KILLED,
        }
    }

    /// The exit code within `limit`, or `None` while it still runs.
    pub async fn wait_for(&self, limit: Duration) -> Option<i64> {
        tokio::time::timeout(limit, self.wait()).await.ok()
    }

    pub fn exit_value(&self) -> Option<i64> {
        *self.exit.borrow()
    }

    pub fn is_alive(&self) -> bool {
        self.exit.borrow().is_none()
    }

    /// Stops the container as Podman and Docker stop one (`POST /containers/{id}/stop?t=`): its stop signal (SIGTERM),
    /// then a kill once `grace` (whole seconds, at least one) has passed. Its output runs to its end before it is
    /// removed. The exit code, or `None` when it didn't end in time; it is then killed and removed.
    pub async fn stop(&self, grace: Duration) -> Option<i64> {
        let seconds = grace.as_secs().max(1);
        let path = format!("/containers/{}/stop?t={seconds}", self.container);
        let limit = Duration::from_secs(seconds + 30);
        let _ = self
            .engine
            .call_for("POST", &path, None, &[204, 304, 404, 409], limit)
            .await;
        let code = self.wait_for(Duration::from_secs(5)).await;
        if code.is_none() {
            self.destroy().await;
        }
        code
    }

    /// Kills and removes the container.
    pub async fn destroy(&self) {
        let path = format!("/containers/{}/kill", self.container);
        let _ = self.engine.call("POST", &path, None, &[204, 404, 409]).await;
        remove(&self.engine, &self.container, &self.gone).await;
    }
}

async fn wait(engine: &Engine, container: &str) -> Option<i64> {
    let path = format!("/containers/{container}/wait");
    let reply = engine
        .call_for("POST", &path, None, crate::engine::OK, Duration::from_secs(30))
        .await
        .ok()?;
    reply.json().ok()?.get("StatusCode")?.as_i64()
}

async fn remove(engine: &Engine, container: &str, gone: &AtomicBool) {
    if gone.swap(true, Ordering::SeqCst) {
        return;
    }
    let path = format!("/containers/{container}?force=1&v=1");
    let _ = engine.call("DELETE", &path, None, &[200, 204, 404, 409]).await;
}
