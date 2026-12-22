use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::process::Command;

use crate::discovery::{self, EngineSocket, EngineStatus};
use crate::host::Env;
use crate::supervisor::BoxFuture;

pub const NONE: &str = "Needs Podman on your server";
pub const NO_SESSION: &str = "Podman couldn't start. The server needs a systemd user session";

const PODMAN: &str = "WORDPERCH_PODMAN";
const IDLE: &str = "--time=60";
const COMMAND_LIMIT: Duration = Duration::from_secs(15);
const ANSWER_LIMIT: Duration = Duration::from_secs(20);
const ANSWER_PAUSE: Duration = Duration::from_secs(3);
const ANSWER_TRIES: u32 = 30;

pub type EnginesFn = Arc<dyn Fn() -> BoxFuture<Engines> + Send + Sync>;

#[derive(Debug)]
struct Service {
    unit: String,
    socket: PathBuf,
    runtime: PathBuf,
    systemctl: PathBuf,
    running: AtomicBool,
}

impl Drop for Service {
    fn drop(&mut self) {
        if self.running.load(Ordering::Relaxed) {
            let [socket, service] = self.units();
            let stop = std::process::Command::new(&self.systemctl)
                .args(["--user", "--quiet", "--no-block", "stop", &socket, &service])
                .env_clear()
                .env("XDG_RUNTIME_DIR", &self.runtime)
                .stdin(Stdio::null())
                .spawn();
            drop(stop);
        }
    }
}

#[derive(Debug, Clone)]
pub struct Engines {
    places: Vec<EngineSocket>,
    service: Option<Arc<Service>>,
    problem: Option<&'static str>,
}

impl Engines {
    pub async fn system(env: &Env, identity: &str) -> Self {
        if cfg!(target_os = "macos") {
            return Self::at(discovery::mac_places(&**env));
        }
        match Service::start(env, identity).await {
            Ok(service) => Self {
                places: vec![EngineSocket::private(&service.socket)],
                service: Some(Arc::new(service)),
                problem: None,
            },
            Err(problem) => Self::unavailable(problem),
        }
    }

    pub fn at(places: Vec<EngineSocket>) -> Self {
        Self {
            places,
            service: None,
            problem: None,
        }
    }

    pub fn unavailable(problem: &'static str) -> Self {
        Self {
            places: Vec::new(),
            service: None,
            problem: Some(problem),
        }
    }

    pub async fn detect(&self) -> EngineStatus {
        if let Some(problem) = self.problem {
            return EngineStatus::Unavailable(problem.to_owned());
        }
        let found = discovery::detect(&self.places, discovery::current_uid());
        tokio::time::timeout(ANSWER_LIMIT, found)
            .await
            .unwrap_or_else(|_| EngineStatus::Unavailable(discovery::NOT_RUNNING.to_owned()))
    }

    pub async fn answering(&self) -> EngineStatus {
        let mut status = self.detect().await;
        for _ in 0..ANSWER_TRIES {
            let EngineStatus::Unavailable(problem) = &status else {
                break;
            };
            if self.service.is_none() {
                break;
            }
            tracing::warn!(problem, "Podman isn't answering yet, so the AI programs wait for it");
            tokio::time::sleep(ANSWER_PAUSE).await;
            status = self.detect().await;
        }
        status
    }

    pub async fn stop(&self) {
        if let Some(service) = &self.service {
            service.stop().await;
        }
    }
}

impl Service {
    async fn start(env: &Env, identity: &str) -> Result<Self, &'static str> {
        let podman = env(PODMAN)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute() && runs(path))
            .or_else(|| program(env, "podman"))
            .ok_or(NONE)?;
        let runtime = env("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .ok_or(NO_SESSION)?;
        let systemctl = program(env, "systemctl").ok_or(NO_SESSION)?;
        let systemd_run = program(env, "systemd-run").ok_or(NO_SESSION)?;
        let digest = crate::sha256(identity.as_bytes());
        let unit = format!("wordperch-podman-{}", digest.get(..12).unwrap_or_default());
        let mut start = [0u8; 3];
        let _ = getrandom::fill(&mut start);
        let start = crate::hex(&start);
        let service = Self {
            socket: runtime.join(&unit).join(format!("{start}.sock")),
            unit,
            runtime,
            systemctl,
            running: AtomicBool::new(false),
        };
        service.stop().await;
        service.running.store(true, Ordering::Relaxed);
        let unit = format!("--unit={}-{start}", service.unit);
        let listen = format!("--socket-property=ListenStream={}", service.socket.display());
        let podman = podman.to_string_lossy();
        let arguments = [
            "--user",
            "--quiet",
            "--collect",
            "--description=WordPerch AI sandbox",
            &unit,
            &listen,
            "--socket-property=SocketMode=0600",
            "--socket-property=DirectoryMode=0700",
            "--socket-property=RemoveOnStop=yes",
            "--service-type=exec",
            "--property=KillMode=process",
            "--property=Delegate=yes",
            &podman,
            "system",
            "service",
            IDLE,
        ];
        if let Err(detail) = service.run(&systemd_run, &arguments).await {
            tracing::warn!(detail, "the private Podman service couldn't start");
            service.stop().await;
            return Err(NO_SESSION);
        }
        Ok(service)
    }

    fn units(&self) -> [String; 2] {
        ["socket", "service"].map(|kind| format!("{}-*.{kind}", self.unit))
    }

    async fn stop(&self) {
        let [socket, service] = self.units();
        drop(
            self.run(&self.systemctl, &["--user", "--quiet", "stop", &socket, &service])
                .await,
        );
        self.running.store(false, Ordering::Relaxed);
        if let Some(folder) = self.socket.parent() {
            drop(std::fs::remove_dir(folder));
        }
    }

    async fn run(&self, program: &Path, arguments: &[&str]) -> Result<(), String> {
        let output = Command::new(program)
            .args(arguments)
            .env_clear()
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(COMMAND_LIMIT, output)
            .await
            .map_err(|_| "it took too long".to_owned())?
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(crate::take(String::from_utf8_lossy(&output.stderr).trim(), 300))
        }
    }
}

fn runs(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

fn program(env: &Env, name: &str) -> Option<PathBuf> {
    std::env::split_paths(&env("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|path| runs(path))
}
