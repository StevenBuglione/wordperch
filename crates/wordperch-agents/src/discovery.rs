//! Finding the container engine (Kotlin `EngineDiscovery`, #154, #179). Rootless Podman is preferred, then rootless
//! Docker. Agent programs run only on a rootless engine (`allow_rootful` false); the owner's status report may name
//! a rootful one with [`ROOTFUL_WARNING`]. Only the standard socket locations are considered, so nothing a reader or
//! model sends can point WordPerch at another engine.

use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::engine::Engine;

pub const ROOTFUL_WARNING: &str = "The container engine runs as root. Anyone who can use it controls this computer. \
     Agent programs still run as an unprivileged user without capabilities, but prefer rootless Podman or Docker.";
pub const NOT_RUNNING: &str =
    "Docker or Podman is installed but not running on your server. Start it, then check again";
pub const NONE: &str = "Needs Docker or Podman on your server";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    Podman,
    Docker,
}

impl EngineKind {
    fn name(self) -> &'static str {
        match self {
            Self::Podman => "Podman",
            Self::Docker => "Docker",
        }
    }
}

/// What WordPerch found; no path or account detail. `architecture` is Go's name for the engine's (`amd64`, `arm64`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineFacts {
    pub kind: EngineKind,
    pub version: String,
    pub api_version: String,
    pub rootless: bool,
    pub virtual_machine: bool,
    pub architecture: String,
}

/// A place an engine may listen, and whether it belongs to this user (rootless) or to root. `virtual_machine` marks
/// macOS's per-user engines, whose root is root only inside their own machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSocket {
    pub kind: EngineKind,
    pub path: PathBuf,
    pub rootless: bool,
    pub virtual_machine: bool,
}

impl EngineSocket {
    fn new(kind: EngineKind, path: PathBuf, rootless: bool, virtual_machine: bool) -> Self {
        Self {
            kind,
            path,
            rootless,
            virtual_machine,
        }
    }
}

/// An engine agent programs may use (with the rootful warning when it runs as root), or why there is none.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant, reason = "made once per detection")]
pub enum EngineStatus {
    Ready {
        facts: EngineFacts,
        engine: Engine,
        warning: Option<String>,
    },
    Unavailable(String),
}

/// The standard Linux sockets, in order of preference.
pub fn candidates(runtime_dir: Option<&Path>) -> Vec<EngineSocket> {
    let mut list = Vec::new();
    if let Some(dir) = runtime_dir.filter(|d| d.is_absolute()) {
        list.push(EngineSocket::new(
            EngineKind::Podman,
            dir.join("podman/podman.sock"),
            true,
            false,
        ));
        list.push(EngineSocket::new(
            EngineKind::Docker,
            dir.join("docker.sock"),
            true,
            false,
        ));
    }
    list.push(EngineSocket::new(
        EngineKind::Podman,
        "/run/podman/podman.sock".into(),
        false,
        false,
    ));
    list.push(EngineSocket::new(
        EngineKind::Docker,
        "/run/docker.sock".into(),
        false,
        false,
    ));
    list.push(EngineSocket::new(
        EngineKind::Docker,
        "/var/run/docker.sock".into(),
        false,
        false,
    ));
    list
}

/// macOS (#179): Podman machine's forwarded socket and Docker Desktop's, all belonging to the signed-in user.
pub fn mac_candidates(home: Option<&Path>, tmp_dir: Option<&Path>) -> Vec<EngineSocket> {
    let mut list = Vec::new();
    let vm = |kind, path| EngineSocket::new(kind, path, false, true);
    if let Some(tmp) = tmp_dir.filter(|d| d.is_absolute()) {
        list.push(vm(
            EngineKind::Podman,
            tmp.join("podman/podman-machine-default-api.sock"),
        ));
    }
    if let Some(home) = home.filter(|d| d.is_absolute()) {
        let machine = home.join(".local/share/containers/podman/machine");
        list.push(vm(EngineKind::Podman, machine.join("podman.sock")));
        list.push(vm(EngineKind::Podman, machine.join("applehv/podman.sock")));
        list.push(vm(EngineKind::Podman, machine.join("qemu/podman.sock")));
        list.push(vm(EngineKind::Docker, home.join(".docker/run/docker.sock")));
    }
    list
}

/// The standard places for this computer. `env` is read only to find this user's own folders; blank values count
/// as unset. Windows' named pipes are not ported: the Rust server runs on Linux and macOS.
pub fn standard(env: &dyn Fn(&str) -> Option<String>) -> Vec<EngineSocket> {
    let get = |name: &str| env(name).filter(|v| !v.trim().is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        mac_candidates(get("HOME").as_deref(), get("TMPDIR").as_deref())
    } else {
        candidates(get("XDG_RUNTIME_DIR").as_deref())
    }
}

/// This process's user id, from `/proc/self` on Linux or a new temporary file elsewhere.
pub fn current_uid() -> Option<u32> {
    if let Ok(meta) = std::fs::metadata("/proc/self") {
        return Some(meta.uid());
    }
    let probe = std::env::temp_dir().join(format!("wp-uid-{}", std::process::id()));
    std::fs::write(&probe, b"").ok()?;
    let uid = std::fs::metadata(&probe).ok().map(|m| m.uid());
    let _ = std::fs::remove_file(&probe);
    uid
}

fn is_socket(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

fn owner(path: &Path) -> Option<u32> {
    std::fs::symlink_metadata(path).ok().map(|m| m.uid())
}

/// The first usable engine among `sockets` (Kotlin `EngineDiscovery.detect`). A rootless socket must belong to
/// `uid` and the engine must report itself rootless; a virtual machine's socket must belong to `uid` too.
pub async fn detect(sockets: &[EngineSocket], allow_rootful: bool, uid: Option<u32>) -> EngineStatus {
    let mut refused: Option<String> = None;
    let mut silent = false;
    for socket in sockets {
        if !is_socket(&socket.path) {
            continue;
        }
        if (socket.rootless || socket.virtual_machine) && (uid.is_none() || owner(&socket.path) != uid) {
            continue;
        }
        let engine = Engine::new(&socket.path);
        let Some(mut facts) = describe(socket.kind, &engine).await else {
            silent = true;
            continue;
        };
        if socket.virtual_machine {
            facts.virtual_machine = true;
            return EngineStatus::Ready {
                facts,
                engine,
                warning: None,
            };
        }
        if socket.rootless && !facts.rootless {
            continue;
        }
        if !facts.rootless {
            if !allow_rootful {
                refused = Some(format!(
                    "Only a rootful {} is available, and it is not allowed",
                    facts.kind.name()
                ));
                continue;
            }
            return EngineStatus::Ready {
                facts,
                engine,
                warning: Some(ROOTFUL_WARNING.to_owned()),
            };
        }
        return EngineStatus::Ready {
            facts,
            engine,
            warning: None,
        };
    }
    EngineStatus::Unavailable(refused.unwrap_or_else(|| if silent { NOT_RUNNING } else { NONE }.to_owned()))
}

fn text(object: &Value, key: &str) -> String {
    match object.get(key) {
        Some(Value::String(s)) => crate::take(s, 40),
        Some(Value::Number(n)) => crate::take(&n.to_string(), 40),
        Some(Value::Bool(b)) => b.to_string(),
        _ => "unknown".to_owned(),
    }
}

/// The engine's version and whether it runs rootless, from its own API; `None` when it does not answer. Podman
/// answering for Docker is named Podman.
pub async fn describe(kind: EngineKind, engine: &Engine) -> Option<EngineFacts> {
    let version = engine.json("GET", "/version", None).await.ok()?;
    let version = version.is_object().then_some(version)?;
    let podman = version.get("Components").and_then(Value::as_array).is_some_and(|c| {
        c.iter()
            .filter_map(|c| c.get("Name").and_then(Value::as_str))
            .any(|n| n.to_lowercase().starts_with("podman"))
    });
    let kind = if podman { EngineKind::Podman } else { kind };
    let info = engine.json("GET", "/info", None).await.ok()?;
    let info = info.is_object().then_some(info)?;
    let options = info.get("SecurityOptions").and_then(Value::as_array);
    let mut rootless = options.is_some_and(|o| {
        o.iter().any(|o| {
            o.as_str()
                .map_or_else(|| o.to_string(), str::to_owned)
                .contains("rootless")
        })
    });
    if kind == EngineKind::Podman && !rootless {
        // Podman's compatible /info may leave the option out, so ask its own API.
        rootless = match engine.raw("GET", "/v4.0.0/libpod/info").await.and_then(|r| r.json()) {
            Ok(own) => own.pointer("/host/security/rootless") == Some(&Value::Bool(true)),
            Err(_) => false,
        };
    }
    let architecture = match text(&version, "Arch").as_str() {
        "x86_64" => "amd64".to_owned(),
        "aarch64" => "arm64".to_owned(),
        other => other.to_owned(),
    };
    Some(EngineFacts {
        kind,
        version: text(&version, "Version"),
        api_version: text(&version, "ApiVersion"),
        rootless,
        virtual_machine: false,
        architecture,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordperch_testkit::engine::{FakeEngine, Kind};

    #[tokio::test]
    async fn rootless_podman_and_docker_are_found_where_kotlin_looks() {
        let dir = tempfile::tempdir().unwrap();
        let uid = current_uid();
        // Only the rootless places under the test's own folder: a test never knocks on a real engine's socket.
        let places = candidates(Some(dir.path()))[..2].to_vec();
        let none = detect(&places, false, uid).await;
        assert!(matches!(&none, EngineStatus::Unavailable(r) if r == NONE));
        for (kind, expected) in [(Kind::Podman, EngineKind::Podman), (Kind::Docker, EngineKind::Docker)] {
            let engine = FakeEngine::start(kind, dir.path()).unwrap();
            let EngineStatus::Ready { facts, warning, .. } = detect(&places, false, uid).await else {
                panic!("no engine");
            };
            assert_eq!(facts.kind, expected);
            assert!(facts.rootless);
            assert_eq!(facts.architecture, "amd64");
            assert_eq!(facts.api_version, "1.41");
            assert_eq!(warning, None);
            drop(engine);
        }
        // Another user's socket is never used.
        let _engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
        let other = detect(&places[..1], false, uid.map(|u| u + 1)).await;
        assert!(matches!(other, EngineStatus::Unavailable(r) if r == NONE));
    }
}
