use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::engine::Engine;

pub const NOT_RUNNING: &str = "Podman is installed but isn't answering on your server";
pub const NONE: &str = crate::service::NONE;
pub const NOT_ROOTLESS: &str = "Podman must run as the server's own user, never as root";
pub const OLDEST: (u32, u32) = (4, 9);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineFacts {
    pub version: String,
    pub api_version: String,
    pub rootless: bool,
    pub virtual_machine: bool,
    pub architecture: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSocket {
    pub path: PathBuf,
    pub virtual_machine: bool,
}

impl EngineSocket {
    pub fn private(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            virtual_machine: false,
        }
    }

    fn machine(path: PathBuf) -> Self {
        Self {
            path,
            virtual_machine: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum EngineStatus {
    Ready { facts: EngineFacts, engine: Engine },
    Unavailable(String),
}

pub fn mac_candidates(home: Option<&Path>, tmp_dir: Option<&Path>) -> Vec<EngineSocket> {
    let mut list = Vec::new();
    if let Some(tmp) = tmp_dir.filter(|d| d.is_absolute()) {
        list.push(EngineSocket::machine(
            tmp.join("podman/podman-machine-default-api.sock"),
        ));
    }
    if let Some(home) = home.filter(|d| d.is_absolute()) {
        let machine = home.join(".local/share/containers/podman/machine");
        for socket in ["podman.sock", "applehv/podman.sock", "qemu/podman.sock"] {
            list.push(EngineSocket::machine(machine.join(socket)));
        }
    }
    list
}

pub fn mac_places(env: &dyn Fn(&str) -> Option<String>) -> Vec<EngineSocket> {
    let get = |name: &str| env(name).filter(|v| !v.trim().is_empty()).map(PathBuf::from);
    mac_candidates(get("HOME").as_deref(), get("TMPDIR").as_deref())
}

pub fn current_uid() -> Option<u32> {
    if let Ok(meta) = std::fs::metadata("/proc/self") {
        return Some(meta.uid());
    }
    let probe = std::env::temp_dir().join(format!("wp-uid-{}", std::process::id()));
    std::fs::write(&probe, b"").ok()?;
    let uid = std::fs::metadata(&probe).ok().map(|m| m.uid());
    drop(std::fs::remove_file(&probe));
    uid
}

fn is_socket(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

fn owner(path: &Path) -> Option<u32> {
    std::fs::symlink_metadata(path).ok().map(|m| m.uid())
}

pub async fn detect(sockets: &[EngineSocket], uid: Option<u32>) -> EngineStatus {
    let mut refused = None;
    for socket in sockets {
        if !is_socket(&socket.path) || uid.is_none() || owner(&socket.path) != uid {
            continue;
        }
        let engine = Engine::new(&socket.path);
        let Some(mut facts) = describe(&engine).await else {
            refused.get_or_insert_with(|| NOT_RUNNING.to_owned());
            continue;
        };
        if !supported(&facts.version) {
            let (major, minor) = OLDEST;
            let oldest = format!("{major}.{minor}");
            refused = Some(format!(
                "Podman {} is too old. WordPerch needs {oldest} or newer",
                facts.version
            ));
            continue;
        }
        facts.virtual_machine = socket.virtual_machine;
        if !facts.rootless && !facts.virtual_machine {
            refused = Some(NOT_ROOTLESS.to_owned());
            continue;
        }
        return EngineStatus::Ready { facts, engine };
    }
    EngineStatus::Unavailable(refused.unwrap_or_else(|| NONE.to_owned()))
}

pub fn supported(version: &str) -> bool {
    let mut parts = version.split(['.', '-']).map(str::parse::<u32>);
    matches!((parts.next(), parts.next()), (Some(Ok(major)), Some(Ok(minor))) if (major, minor) >= OLDEST)
}

fn text(object: &Value, key: &str) -> String {
    match object.get(key) {
        Some(Value::String(s)) => crate::take(s, 40),
        Some(Value::Number(n)) => crate::take(&n.to_string(), 40),
        Some(Value::Bool(b)) => b.to_string(),
        _ => "unknown".to_owned(),
    }
}

pub async fn describe(engine: &Engine) -> Option<EngineFacts> {
    let version = engine.json("GET", "/version", None).await.ok()?;
    let podman = version.get("Components").and_then(Value::as_array).is_some_and(|c| {
        c.iter()
            .filter_map(|c| c.get("Name").and_then(Value::as_str))
            .any(|n| n.to_lowercase().starts_with("podman"))
    });
    if !podman {
        return None;
    }
    let own = engine
        .raw("GET", "/v4.0.0/libpod/info")
        .await
        .and_then(|r| r.json())
        .ok()?;
    let rootless = own.pointer("/host/security/rootless") == Some(&Value::Bool(true));
    let architecture = match text(&version, "Arch").as_str() {
        "x86_64" => "amd64".to_owned(),
        "aarch64" => "arm64".to_owned(),
        other => other.to_owned(),
    };
    Some(EngineFacts {
        version: text(&version, "Version"),
        api_version: text(&version, "ApiVersion"),
        rootless,
        virtual_machine: false,
        architecture,
    })
}
