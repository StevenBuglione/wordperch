use std::ffi::OsString;
use std::io::{self, Read as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wordperch_address_api::program::{Said, Told};
use wordperch_manager_api::{Code, Problem, Service, Step};

use crate::health::{self, Expected, Reach};

const LAST_WORDS: usize = 2000;
const NOT_STARTED: i32 = 126;
const NOT_FOUND: i32 = 127;
const STOP_LIMIT: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub environment: Vec<(String, OsString)>,
    pub apart: bool,
}

pub trait Host {
    fn is_root(&self) -> bool;
    fn check_services(&self) -> Result<(), Problem>;
    fn reload(&self) -> Result<(), Problem>;
    fn enable(&self, unit: &str) -> Result<(), Problem>;
    fn disable(&self, unit: &str) -> Result<(), Problem>;
    fn start(&self, unit: &str) -> Result<(), Problem>;
    fn stop(&self, unit: &str) -> Result<(), Problem>;
    fn state(&self, unit: &str) -> Service;
    fn is_enabled(&self, unit: &str) -> bool;
    fn starts_with_computer(&self) -> bool;
    fn start_with_computer(&self) -> bool;
    fn server(&self, run: &Run) -> Result<String, String>;
    fn starts(&self, program: &Path) -> Result<(), String>;
    fn served(&self, base: &str) -> Option<(String, i64)>;
    fn trial(&self, run: &Run, expected: &Expected, limit: Duration) -> Result<(), String>;
    fn ready(&self, expected: &Expected) -> Result<(), String>;
    fn reach(&self, expected: &Expected) -> Result<(), Reach>;
    fn about_address(&self, folder: &Path, said: &Said) -> io::Result<Told>;
    fn kavita(&self) -> Option<String>;
    fn reads_records(&self, manager: &Path, root: &Path) -> bool;
    fn is_port_free(&self, port: u16) -> bool;
    fn free_port(&self) -> io::Result<u16>;
    fn free_space(&self, folder: &Path) -> io::Result<u64>;
    fn read(&self, url: &str, limit: u64) -> Result<Vec<u8>, String>;
    fn download(&self, url: &str, sha256: &str, limit: u64, to: &Path) -> Result<(), String>;
    fn pause(&self, time: Duration);
    fn passed(&self, _step: Step, _point: &'static str) {}
}

#[derive(Debug, Clone, Copy, Default)]
pub struct System;

fn systemctl(args: &[&str]) -> io::Result<std::process::Output> {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdin(Stdio::null())
        .output()
}

fn service(what: &str, args: &[&str]) -> Result<(), Problem> {
    let output = systemctl(args).map_err(|error| crate::failed(what, &error))?;
    if output.status.success() {
        return Ok(());
    }
    let said = last_words(&output.stderr);
    Err(Problem::new(Code::Failed, format!("WordPerch couldn't {what}: {said}")))
}

fn last_words(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let text = text.trim();
    let from = text
        .char_indices()
        .rev()
        .take(LAST_WORDS)
        .last()
        .map_or(0, |(at, _)| at);
    text.get(from..).unwrap_or_default().to_owned()
}

fn command(run: &Run) -> Command {
    let mut command = Command::new(&run.program);
    command.args(&run.args);
    if run.apart {
        command.env_clear();
        command.env("PATH", "");
    } else {
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(|name| name.starts_with("WORDPERCH_")) {
                command.env_remove(name);
            }
        }
    }
    command.envs(run.environment.iter().map(|(name, value)| (name, value)));
    command
}

pub(crate) fn read_settings(script: &str, folder: &Path, build: u32) -> io::Result<std::process::Output> {
    let mut shell = Command::new("sh");
    shell.env_clear();
    for name in ["HOME", "PATH"] {
        if let Some(value) = std::env::var_os(name) {
            shell.env(name, value);
        }
    }
    shell
        .args(["-c", script, "sh"])
        .arg(folder)
        .arg(build.to_string())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
}

pub fn removes_later(file: &Path, left: Duration) -> bool {
    Command::new("systemd-run")
        .args(["--user", "--quiet", "--collect", "--timer-property=AccuracySec=1s"])
        .arg(format!("--on-active={}s", left.as_secs().max(1)))
        .args(["rm", "-f", "--"])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|ended| ended.success())
}

pub fn become_server(run: &Run) -> io::Error {
    command(run).exec()
}

fn end(child: &mut Child) {
    let asked = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .is_some_and(|pid| rustix::process::kill_process(pid, rustix::process::Signal::TERM).is_ok());
    let since = Instant::now();
    while asked && since.elapsed() < STOP_LIMIT {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        System.pause(PAUSE);
    }
    drop(child.kill());
    drop(child.wait());
}

impl Host for System {
    fn is_root(&self) -> bool {
        rustix::process::getuid().is_root()
    }

    fn check_services(&self) -> Result<(), Problem> {
        let missing =
            |why: String| Problem::new(Code::NoUserServices, format!("systemd can't run your services: {why}"));
        let output =
            systemctl(&["show", "--property=Version", "--value"]).map_err(|error| missing(format!("{error}.")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(missing(last_words(&output.stderr)))
        }
    }

    fn reload(&self) -> Result<(), Problem> {
        service("reload its services", &["daemon-reload"])
    }

    fn enable(&self, unit: &str) -> Result<(), Problem> {
        service(
            "set the server to start with the computer",
            &["enable", "--quiet", unit],
        )
    }

    fn disable(&self, unit: &str) -> Result<(), Problem> {
        service(
            "stop the server from starting with the computer",
            &["disable", "--quiet", unit],
        )
    }

    fn start(&self, unit: &str) -> Result<(), Problem> {
        drop(systemctl(&["reset-failed", "--quiet", unit]));
        service("start its service", &["start", "--quiet", unit])
    }

    fn stop(&self, unit: &str) -> Result<(), Problem> {
        service("stop its service", &["stop", "--quiet", unit])
    }

    fn state(&self, unit: &str) -> Service {
        let Ok(output) = systemctl(&["show", "--property=LoadState,ActiveState", unit]) else {
            return Service::Missing;
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let value = |name: &str| text.lines().find_map(|line| line.strip_prefix(name));
        match (value("LoadState="), value("ActiveState=")) {
            (Some("loaded"), Some("active" | "reloading" | "deactivating")) => Service::Running,
            (Some("loaded"), Some("activating")) => Service::Starting,
            (Some("loaded"), Some("failed")) => Service::Failed,
            (Some("loaded"), _) => Service::Stopped,
            _ => Service::Missing,
        }
    }

    fn is_enabled(&self, unit: &str) -> bool {
        systemctl(&["is-enabled", "--quiet", unit]).is_ok_and(|output| output.status.success())
    }

    fn starts_with_computer(&self) -> bool {
        Command::new("loginctl")
            .args(["show-user", "--property=Linger", "--value"])
            .arg(rustix::process::getuid().as_raw().to_string())
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|output| output.stdout.trim_ascii() == b"yes")
    }

    fn start_with_computer(&self) -> bool {
        let asked = Command::new("loginctl")
            .args(["--no-ask-password", "enable-linger"])
            .stdin(Stdio::null())
            .output();
        asked.is_ok_and(|output| output.status.success())
    }

    fn server(&self, run: &Run) -> Result<String, String> {
        let output = command(run)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        } else {
            Err(last_words(&output.stderr))
        }
    }

    fn starts(&self, program: &Path) -> Result<(), String> {
        let output = Command::new(program)
            .arg("--version")
            .env_clear()
            .stdin(Stdio::null())
            .output()
            .map_err(|error| error.to_string())?;
        match output.status.code() {
            None | Some(NOT_STARTED..=NOT_FOUND) => Err(last_words(&output.stderr)),
            Some(_) => Ok(()),
        }
    }

    fn served(&self, base: &str) -> Option<(String, i64)> {
        health::served(base)
    }

    fn trial(&self, run: &Run, expected: &Expected, limit: Duration) -> Result<(), String> {
        let (mut reader, writer) = io::pipe().map_err(|error| error.to_string())?;
        let mut child = command(run)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(writer)
            .spawn()
            .map_err(|error| error.to_string())?;
        let log = std::thread::spawn(move || {
            let mut kept = Vec::new();
            let mut buffer = [0_u8; 4096];
            while let Ok(count @ 1..) = reader.read(&mut buffer) {
                kept.extend_from_slice(buffer.get(..count).unwrap_or_default());
                let extra = kept.len().saturating_sub(8 * LAST_WORDS);
                kept.drain(..extra);
            }
            kept
        });
        let since = Instant::now();
        let outcome = loop {
            match child.try_wait() {
                Ok(None) => {}
                Ok(Some(_)) | Err(_) => break Err("it stopped by itself".to_owned()),
            }
            match health::check(expected) {
                Ok(()) => break Ok(()),
                Err(why) if since.elapsed() > limit => break Err(why),
                Err(_) => self.pause(PAUSE),
            }
        };
        end(&mut child);
        let said = log.join().unwrap_or_default();
        outcome.map_err(|why| format!("{why}. {}", last_words(&said)).trim_end().to_owned())
    }

    fn ready(&self, expected: &Expected) -> Result<(), String> {
        health::check(expected)
    }

    fn reach(&self, expected: &Expected) -> Result<(), Reach> {
        health::reach(expected)
    }

    fn about_address(&self, folder: &Path, said: &Said) -> io::Result<Told> {
        crate::ask::about_address(folder, said)
    }

    fn kavita(&self) -> Option<String> {
        health::kavita()
    }

    fn reads_records(&self, manager: &Path, root: &Path) -> bool {
        Command::new(manager)
            .arg("--folder")
            .arg(root)
            .args(["status", "--json"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn is_port_free(&self, port: u16) -> bool {
        TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).is_ok()
    }

    fn free_port(&self) -> io::Result<u16> {
        Ok(TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?
            .local_addr()?
            .port())
    }

    fn free_space(&self, folder: &Path) -> io::Result<u64> {
        let found = rustix::fs::statvfs(folder)?;
        Ok(found.f_bavail.saturating_mul(found.f_frsize))
    }

    fn read(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        crate::web::read(url, limit)
    }

    fn download(&self, url: &str, sha256: &str, limit: u64, to: &Path) -> Result<(), String> {
        crate::web::download(url, sha256, limit, to)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the manager waits on its own thread; no runtime runs while it does"
    )]
    fn pause(&self, time: Duration) {
        std::thread::sleep(time);
    }
}
