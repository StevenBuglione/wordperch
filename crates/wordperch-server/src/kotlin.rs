//! The Kotlin server, run as a child until every route has moved to Rust.
//!
//! The child gets this process's environment with these changes: it listens on a private loopback port, it keeps
//! the public port as `WORDPERCH_LOCAL_PORT` (so the origins it trusts stay the public ones), and it shares this
//! start's boot ID and internal secret (see `docs/v2.0/platform/rust-server-shared-state.md`). If it exits, it is
//! started again after a pause that doubles up to 30 seconds and resets once a run has lasted a minute.

use std::ffi::OsString;
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::watch;

/// How to start the Kotlin server.
#[derive(Debug, Clone)]
pub(crate) struct Kotlin {
    /// `WORDPERCH_KOTLIN_SERVER`: the Kotlin distribution's `bin/wordperch`.
    pub(crate) program: PathBuf,
    /// The private loopback port it listens on.
    pub(crate) port: u16,
    /// The port clients reach, which the child must keep trusting as its own.
    pub(crate) public_port: u16,
    pub(crate) boot_id: String,
    pub(crate) secret: String,
    /// `WORDPERCH_KOTLIN_OFF`: the background runners Rust runs instead (`provider-sessions`, `catalog-sync-runs` and
    /// `sign-in-wall` while Rust answers its routes), or `None` to leave the variable as the environment has it.
    pub(crate) off: Option<String>,
    /// Where Kotlin reaches the front door's own hooks (`WORDPERCH_FRONT_DOOR_URL`): set while Rust answers its
    /// routes, so Kotlin's `originals` switch sends every book it would prepare there.
    pub(crate) front_door: Option<String>,
}

impl Kotlin {
    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .env("WORDPERCH_BIND_ADDRESS", "127.0.0.1")
            .env("WORDPERCH_PORT", self.port.to_string())
            .env("WORDPERCH_BOOT_ID", &self.boot_id)
            .env("WORDPERCH_INTERNAL_SECRET", &self.secret)
            .env_remove("WORDPERCH_KOTLIN_SERVER")
            .kill_on_drop(true);
        if let Some(off) = &self.off {
            command.env("WORDPERCH_KOTLIN_OFF", off);
        }
        if let Some(front_door) = &self.front_door {
            command.env("WORDPERCH_FRONT_DOOR_URL", front_door);
        }
        if std::env::var_os("WORDPERCH_LOCAL_PORT").is_none() {
            command.env("WORDPERCH_LOCAL_PORT", self.public_port.to_string());
        }
        command
    }

    /// Runs the child until `stop` turns true, restarting it when it exits, and reports whether it is ready.
    pub(crate) async fn supervise(self, ready: watch::Sender<bool>, mut stop: watch::Receiver<bool>) {
        let mut pause = Duration::from_secs(1);
        while !*stop.borrow() {
            let started = Instant::now();
            let mut child = match self.command().spawn() {
                Ok(child) => child,
                Err(error) => {
                    tracing::error!(%error, program = %self.program.display(), "could not start the Kotlin server");
                    if wait_or_stop(&mut stop, pause).await {
                        return;
                    }
                    pause = (pause * 2).min(Duration::from_secs(30));
                    continue;
                }
            };
            tracing::info!(pid = child.id(), port = self.port, "started the Kotlin server");
            let status = tokio::select! {
                status = self.watch(&mut child, &ready) => status,
                () = stopped(&mut stop) => {
                    ready.send_replace(false);
                    terminate(&mut child).await;
                    return;
                }
            };
            ready.send_replace(false);
            tracing::warn!(?status, "the Kotlin server stopped; starting it again");
            if started.elapsed() > Duration::from_secs(60) {
                pause = Duration::from_secs(1);
            }
            if wait_or_stop(&mut stop, pause).await {
                return;
            }
            pause = (pause * 2).min(Duration::from_secs(30));
        }
    }

    /// Marks the child ready once it answers `/health/live`, then waits for it to exit.
    async fn watch(&self, child: &mut Child, ready: &watch::Sender<bool>) -> std::io::Result<ExitStatus> {
        let started = Instant::now();
        loop {
            tokio::select! {
                status = child.wait() => return status,
                () = tokio::time::sleep(Duration::from_millis(50)) => {
                    if live(self.port).await {
                        tracing::info!(after_ms = started.elapsed().as_millis(), "the Kotlin server is ready");
                        ready.send_replace(true);
                        return child.wait().await;
                    }
                }
            }
        }
    }
}

/// Sleeps, returning early with `true` if asked to stop.
async fn wait_or_stop(stop: &mut watch::Receiver<bool>, pause: Duration) -> bool {
    tokio::select! {
        () = tokio::time::sleep(pause) => *stop.borrow(),
        () = stopped(stop) => true,
    }
}

/// Resolves once asked to stop.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|stop| *stop).await;
}

/// Asks the child to stop, and kills it if it hasn't within 30 seconds.
async fn terminate(child: &mut Child) {
    if let Some(pid) = child.id().and_then(|pid| i32::try_from(pid).ok()) {
        let _ = kill(Pid::from_raw(pid), Signal::SIGTERM);
        if let Ok(status) = tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
            tracing::info!(?status, "the Kotlin server stopped");
            return;
        }
        tracing::warn!("the Kotlin server did not stop within 30 seconds; killing it");
    }
    let _ = child.kill().await;
}

/// Whether the child answers `GET /health/live` with 200. A plain HTTP/1.0 request, so no client is needed.
async fn live(port: u16) -> bool {
    let attempt = async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
        stream
            .write_all(b"GET /health/live HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n")
            .await?;
        let mut head = [0; 12];
        stream.read_exact(&mut head).await?;
        std::io::Result::Ok(head.starts_with(b"HTTP/1.") && &head[8..12] == b" 200")
    };
    tokio::time::timeout(Duration::from_secs(2), attempt)
        .await
        .is_ok_and(|ok| ok.unwrap_or(false))
}

/// Replaces this process with the Kotlin server running a command line: `backup export-since|import-writes`, until
/// M10 slice S2b moves them.
pub(crate) fn exec_command(program: &PathBuf, args: &[OsString]) -> anyhow::Error {
    let error = std::process::Command::new(program)
        .args(args)
        .env_remove("WORDPERCH_KOTLIN_SERVER")
        .exec();
    anyhow::Error::new(error).context(format!("could not run the Kotlin server at {}", program.display()))
}
