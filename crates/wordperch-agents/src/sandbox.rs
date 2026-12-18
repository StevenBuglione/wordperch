//! The container shape for each role, the gate that refuses any other shape before the container exists, and the
//! read-back check that the engine kept every setting (Kotlin `sandbox/Sandbox.kt`, ported unchanged).
//!
//! The settings follow #154's engine check: non-root, read-only root filesystem, every capability dropped,
//! `no-new-privileges`, the engine's default seccomp, tmpfs `/work` and `/tmp`, process and memory limits, no host
//! mounts, no engine socket and no terminal. Bodies are JSON values so the gate reads exactly what is sent.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::Refused;
use crate::discovery::EngineKind;

pub const LABEL: &str = "dev.wordperch.agent";
pub const PREFIX: &str = "wp-agent-";
pub const PROFILE: &str = "/profile";
pub const AGENT_USER: &str = "1000:1000";

/// The fixed preparation step: the reader's volume belongs to the agent's user and nobody else.
pub const PREPARE_ENTRYPOINT: [&str; 2] = ["/bin/sh", "-c"];
pub const PREPARE_COMMAND: [&str; 1] = ["chmod 0700 /profile && chown 1000:1000 /profile"];

const DEFAULT_NETWORKS: [&str; 8] = [
    "bridge",
    "host",
    "default",
    "podman",
    "pasta",
    "slirp4netns",
    "container",
    "private",
];
const UNSAFE_SECURITY: [&str; 5] = [
    "unconfined",
    "label=disable",
    "label:disable",
    "no-new-privileges=false",
    "no-new-privileges:false",
];
const NO_NEW_PRIVILEGES: [&str; 3] = ["no-new-privileges", "no-new-privileges:true", "no-new-privileges=true"];

#[allow(clippy::expect_used, reason = "fixed patterns")]
static IMAGE_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new("^sha256:[0-9a-f]{64}$").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed patterns")]
static FORBIDDEN_ENV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(DOCKER_|CONTAINER_HOST|PODMAN_|SSH_AUTH_SOCK|XDG_RUNTIME_DIR|WAYLAND_|DISPLAY|DBUS_)")
        .expect("pattern")
});
#[allow(clippy::expect_used, reason = "fixed patterns")]
static USER: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[1-9][0-9]{0,9}:[1-9][0-9]{0,9}$").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed patterns")]
static IPV4: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[0-9]{1,3}(\\.[0-9]{1,3}){3}$").expect("pattern"));

/// The kinds of container the runtime starts. Each has a fixed shape the gate checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// An agent program: non-root, no capabilities, no network or only an internal one through the proxy.
    Agent,
    /// The one-time step that gives a new reader volume to the agent's user: root with only `CHOWN`, no network.
    Prepare,
    /// The egress proxy: non-root, no capabilities, no mounts.
    Proxy,
}

impl Role {
    /// The label value and container-name part: `agent`, `prepare`, `proxy`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Prepare => "prepare",
            Self::Proxy => "proxy",
        }
    }

    /// Kotlin's enum name, as the gate's messages print it.
    fn upper(self) -> &'static str {
        match self {
            Self::Agent => "AGENT",
            Self::Prepare => "PREPARE",
            Self::Proxy => "PROXY",
        }
    }

    fn caps(self) -> &'static [&'static str] {
        match self {
            Self::Prepare => &["CHOWN"],
            Self::Agent | Self::Proxy => &[],
        }
    }
}

/// No network; an internal one whose only way out is the egress proxy; or, for the proxy alone, the egress network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Network {
    None,
    /// `direct` are addresses on the same internal network reached without the proxy.
    Internal {
        name: String,
        proxy: String,
        direct: Vec<String>,
    },
    Outbound(String),
}

impl Network {
    /// An internal network; every direct address must be IPv4.
    pub fn internal(name: &str, proxy: &str, direct: Vec<String>) -> Result<Self, Refused> {
        if !direct.iter().all(|d| IPV4.is_match(d)) {
            return Err(Refused::new(
                "a direct address is an IPv4 address on the internal network",
            ));
        }
        Ok(Self::Internal {
            name: name.to_owned(),
            proxy: proxy.to_owned(),
            direct,
        })
    }
}

/// One container WordPerch asks for. Everything here comes from WordPerch's own recipe and code, never from a
/// reader, a device or a model. `image` is a local image id: nothing is pulled.
#[derive(Clone, PartialEq, Eq)]
pub struct Run {
    pub role: Role,
    pub image: String,
    pub command: Vec<String>,
    pub entrypoint: Option<Vec<String>>,
    pub environment: BTreeMap<String, String>,
    /// The reader's own volume, mounted at `/profile`.
    pub volume: Option<String>,
    /// Mounts `volume` read-only (#175).
    pub volume_read_only: bool,
    pub network: Network,
    pub memory_mib: i64,
    pub processes: i64,
    pub user: String,
    /// Which provider the container belongs to, for cleanup. Never a reader identifier.
    pub provider: String,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SandboxRun({}, {})", self.role.upper(), self.provider)
    }
}

impl Run {
    /// A run with Kotlin's defaults: no entrypoint, environment or volume, no network, 1024 MiB, 256 processes and
    /// the agent's user.
    pub fn new(role: Role, image: &str, command: &[&str], provider: &str) -> Self {
        Self {
            role,
            image: image.to_owned(),
            command: command.iter().map(|c| (*c).to_owned()).collect(),
            entrypoint: None,
            environment: BTreeMap::new(),
            volume: None,
            volume_read_only: false,
            network: Network::None,
            memory_mib: 1024,
            processes: 256,
            user: AGENT_USER.to_owned(),
            provider: provider.to_owned(),
        }
    }
}

fn tmpfs(kind: EngineKind, size: &str, exec: bool) -> String {
    // Podman's compatible API refuses uid= and gid=, so there the mount is sticky and only the agent's user writes it.
    let owner = if kind == EngineKind::Docker {
        "uid=1000,gid=1000,mode=0700"
    } else {
        "mode=1777"
    };
    format!(
        "rw,nosuid,nodev,{}size={size},{owner}",
        if exec { "" } else { "noexec," }
    )
}

fn strings<S: AsRef<str>>(values: &[S]) -> Value {
    Value::Array(values.iter().map(|v| Value::String(v.as_ref().to_owned())).collect())
}

/// The create request for `run` on an engine of `kind` (Kotlin `Sandbox.spec`), keys in Kotlin's order.
pub fn spec(run: &Run, kind: EngineKind) -> Value {
    let memory = run.memory_mib << 20;
    let network_mode = match &run.network {
        Network::None => "none".to_owned(),
        Network::Internal { name, .. } | Network::Outbound(name) => name.clone(),
    };
    let mut environment = run.environment.clone();
    if let Network::Internal { proxy, direct, .. } = &run.network {
        for key in ["HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy"] {
            environment.insert(key.to_owned(), proxy.clone());
        }
        let mut none = vec!["localhost".to_owned(), "127.0.0.1".to_owned(), "::1".to_owned()];
        none.extend(direct.iter().cloned());
        environment.insert("NO_PROXY".to_owned(), none.join(","));
    }
    let prepare = run.role == Role::Prepare;
    let agent = run.role == Role::Agent;
    let mut body = Map::new();
    body.insert("Image".into(), json!(run.image));
    body.insert(
        "Cmd".into(),
        if prepare {
            strings(&PREPARE_COMMAND)
        } else {
            strings(&run.command)
        },
    );
    if prepare {
        body.insert("Entrypoint".into(), strings(&PREPARE_ENTRYPOINT));
    } else if let Some(entry) = &run.entrypoint {
        body.insert("Entrypoint".into(), strings(entry));
    }
    body.insert("User".into(), json!(if prepare { "0:0" } else { run.user.as_str() }));
    body.insert("WorkingDir".into(), json!(if agent { "/work" } else { "/" }));
    // Kotlin's `toSortedMap()` orders by UTF-16 code units, as a BTreeMap of UTF-8 strings does for these names.
    let env: Vec<String> = environment.iter().map(|(k, v)| format!("{k}={v}")).collect();
    body.insert("Env".into(), strings(&env));
    body.insert("AttachStdin".into(), json!(agent));
    body.insert("AttachStdout".into(), json!(true));
    body.insert("AttachStderr".into(), json!(true));
    body.insert("OpenStdin".into(), json!(agent));
    body.insert("StdinOnce".into(), json!(agent));
    body.insert("Tty".into(), json!(false));
    body.insert("NetworkDisabled".into(), json!(network_mode == "none"));
    body.insert(
        "Labels".into(),
        json!({ LABEL: run.role.name(), format!("{LABEL}.provider"): run.provider }),
    );
    body.insert("HostConfig".into(), host_config(run, kind, &network_mode, memory));
    Value::Object(body)
}

fn host_config(run: &Run, kind: EngineKind, network_mode: &str, memory: i64) -> Value {
    let mut host = Map::new();
    host.insert("NetworkMode".into(), json!(network_mode));
    host.insert("ReadonlyRootfs".into(), json!(true));
    host.insert("CapDrop".into(), json!(["ALL"]));
    host.insert("CapAdd".into(), strings(run.role.caps()));
    host.insert("SecurityOpt".into(), json!(["no-new-privileges"]));
    host.insert("Privileged".into(), json!(false));
    host.insert("PidsLimit".into(), json!(run.processes));
    host.insert("Memory".into(), json!(memory));
    host.insert("MemorySwap".into(), json!(memory));
    host.insert("NanoCpus".into(), json!(2_000_000_000_i64));
    host.insert("LogConfig".into(), json!({"Type": "none"}));
    if run.role == Role::Agent {
        host.insert(
            "Tmpfs".into(),
            json!({"/work": tmpfs(kind, "32m", false), "/tmp": tmpfs(kind, "256m", true)}),
        );
    }
    // NoCopy: an engine never copies the image's folder, or its owner, into a reader's volume (#175).
    let mounts: Vec<Value> = run
        .volume
        .iter()
        .map(|volume| {
            json!({"Type": "volume", "Source": volume, "Target": PROFILE, "ReadOnly": run.volume_read_only,
                "VolumeOptions": {"NoCopy": true}})
        })
        .collect();
    host.insert("Mounts".into(), Value::Array(mounts));
    host.insert("AutoRemove".into(), json!(false));
    Value::Object(host)
}

fn text<'a>(object: &'a Value, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

/// Kotlin's `strings`: the array's string items (numbers and booleans as their content), else empty.
fn list(object: &Value, key: &str) -> Vec<String> {
    object
        .get(key)
        .and_then(Value::as_array)
        .map_or_default(|items| items.iter().filter_map(content).collect())
}

fn content(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// kotlinx's `booleanOrNull`: `true`/`false` as a boolean or a string.
fn boolean(value: Option<&Value>) -> Option<bool> {
    match value? {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Value::String(s) if s.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

/// kotlinx's `longOrNull`.
fn long(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        Some(_) => false,
    }
}

fn need(condition: bool, why: impl FnOnce() -> String) -> Result<(), Refused> {
    if condition {
        Ok(())
    } else {
        Err(Refused::new(format!("sandbox: {}", why())))
    }
}

/// The gate (Kotlin `Sandbox.check`). Any missing or weakened property refuses the container before it exists.
pub fn check(spec: &Value, role: Role) -> Result<(), Refused> {
    let host = spec
        .get("HostConfig")
        .filter(|h| h.is_object())
        .ok_or_else(|| Refused::new("sandbox: no host configuration"))?;
    need(IMAGE_ID.is_match(text(spec, "Image").unwrap_or("")), || {
        "the image must be a local image id".into()
    })?;
    need(boolean(host.get("ReadonlyRootfs")) == Some(true), || {
        "the root filesystem must be read-only".into()
    })?;
    need(list(host, "CapDrop") == ["ALL"], || {
        "every capability must be dropped".into()
    })?;
    let allowed = role.caps();
    need(
        list(host, "CapAdd").iter().all(|c| allowed.contains(&c.as_str())),
        || format!("{} may add only [{}]", role.upper(), allowed.join(", ")),
    )?;
    let security = list(host, "SecurityOpt");
    need(security.iter().any(|o| NO_NEW_PRIVILEGES.contains(&o.as_str())), || {
        "no-new-privileges is required".into()
    })?;
    need(
        security.iter().all(|o| UNSAFE_SECURITY.iter().all(|u| !o.contains(u))),
        || "seccomp, AppArmor and SELinux stay on".into(),
    )?;
    need(boolean(host.get("Privileged")) == Some(false), || {
        "privileged containers are refused".into()
    })?;
    need(
        empty(host.get("Binds")) && empty(host.get("Devices")) && empty(host.get("VolumesFrom")),
        || "Binds, Devices and VolumesFrom are refused".into(),
    )?;
    for mode in ["PidMode", "IpcMode", "UTSMode", "UsernsMode", "CgroupnsMode"] {
        let value = host.get(mode).and_then(content);
        need(matches!(value.as_deref(), None | Some("" | "private")), || {
            format!("{mode} must not share a host namespace")
        })?;
    }
    let pids = long(host.get("PidsLimit")).unwrap_or(0);
    let memory = long(host.get("Memory")).unwrap_or(0);
    need((1..=4096).contains(&pids), || "a process limit is required".into())?;
    need(
        (1..=(8_i64 << 30)).contains(&memory) && long(host.get("MemorySwap")) == Some(memory),
        || "a memory limit without swap is required".into(),
    )?;
    need(boolean(spec.get("Tty")) != Some(true), || {
        "no terminal is allocated".into()
    })?;
    check_user(spec, role)?;
    check_network(spec, host, role)?;
    check_mounts(spec, host, role)
}

fn check_user(spec: &Value, role: Role) -> Result<(), Refused> {
    let user = spec.get("User").and_then(content).unwrap_or_default();
    if role == Role::Prepare {
        need(
            user == "0:0" && list(spec, "Cmd") == PREPARE_COMMAND && list(spec, "Entrypoint") == PREPARE_ENTRYPOINT,
            || "prepare runs only the fixed ownership step".into(),
        )
    } else {
        need(USER.is_match(&user), || {
            format!("the {} runs as a non-root user", role.upper())
        })
    }
}

fn check_network(spec: &Value, host: &Value, role: Role) -> Result<(), Refused> {
    let network = host.get("NetworkMode").and_then(content);
    need(
        network.as_deref().is_some_and(|n| !DEFAULT_NETWORKS.contains(&n)),
        || "default networks are refused".into(),
    )?;
    let network = network.unwrap_or_default();
    match role {
        Role::Prepare => need(network == "none", || "prepare has no network".into()),
        Role::Proxy => need(network.starts_with(PREFIX) && network.ends_with("-out"), || {
            "the proxy starts on an egress network".into()
        }),
        Role::Agent => {
            need(
                network == "none" || (network.starts_with(PREFIX) && network.ends_with("-int")),
                || "an agent has no network or an internal one".into(),
            )?;
            if network == "none" {
                return Ok(());
            }
            need(
                list(spec, "Env").iter().any(|e| e.starts_with("HTTPS_PROXY=http://")),
                || "a networked agent uses the egress proxy".into(),
            )
        }
    }
}

fn check_mounts(spec: &Value, host: &Value, role: Role) -> Result<(), Refused> {
    let tmpfs: Vec<&String> = host
        .get("Tmpfs")
        .and_then(Value::as_object)
        .map_or_default(|t| t.keys().collect());
    need(tmpfs.iter().all(|k| *k == "/work" || *k == "/tmp"), || {
        "tmpfs only at /work and /tmp".into()
    })?;
    let mounts: Vec<&Value> = host
        .get("Mounts")
        .and_then(Value::as_array)
        .map_or_default(|m| m.iter().collect());
    for mount in &mounts {
        need(text(mount, "Type") == Some("volume"), || {
            "only named volumes are mounted, never a host path".into()
        })?;
        need(
            role != Role::Proxy
                && text(mount, "Target") == Some(PROFILE)
                && text(mount, "Source").unwrap_or("").starts_with(PREFIX),
            || format!("the only volume is a reader's own volume at {PROFILE}"),
        )?;
        let no_copy = mount.get("VolumeOptions").and_then(|o| o.get("NoCopy"));
        need(boolean(no_copy) == Some(true), || {
            "nothing from the image is copied into a reader's volume".into()
        })?;
    }
    need(mounts.len() <= 1, || "at most one reader volume".into())?;
    need(
        mounts.iter().all(|m| {
            let source = text(m, "Source").unwrap_or("");
            [".sock", "docker", "podman"].iter().all(|s| !source.contains(s))
        }),
        || "no engine socket may be mounted".into(),
    )?;
    for entry in list(spec, "Env") {
        let name = entry.split('=').next().unwrap_or("").to_owned();
        need(!FORBIDDEN_ENV.is_match(&entry), || {
            format!("environment variable {name} is refused")
        })?;
    }
    Ok(())
}

fn engine(condition: bool, why: impl FnOnce() -> String) -> Result<(), Refused> {
    if condition {
        Ok(())
    } else {
        Err(Refused::new(format!("engine: {}", why())))
    }
}

fn caps(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|v| {
            let upper = v.to_uppercase();
            upper.strip_prefix("CAP_").map_or(upper.clone(), str::to_owned)
        })
        .collect()
}

/// Reads the created container back and confirms the engine kept the sandbox (Kotlin `Sandbox.verify`). Podman's
/// compatible API lists dropped capabilities one by one, so for Podman `libpod` (its own inspection) must show the
/// bounding and effective sets hold nothing beyond what the role adds.
pub fn verify(inspect: &Value, spec: &Value, kind: EngineKind, libpod: Option<&Value>) -> Result<(), Refused> {
    let host = inspect
        .get("HostConfig")
        .filter(|h| h.is_object())
        .ok_or_else(|| Refused::new("engine: no host configuration"))?;
    let wanted = spec.get("HostConfig").cloned().unwrap_or(Value::Null);
    engine(boolean(host.get("ReadonlyRootfs")) == Some(true), || {
        "the root filesystem is not read-only".into()
    })?;
    engine(boolean(host.get("Privileged")) != Some(true), || {
        "the container is privileged".into()
    })?;
    engine(
        list(host, "SecurityOpt")
            .iter()
            .any(|o| o.contains("no-new-privileges")),
        || "no-new-privileges was dropped".into(),
    )?;
    let allowed = list(&wanted, "CapAdd");
    let within = |values: Vec<String>| values.iter().all(|c| allowed.contains(c));
    engine(within(caps(&list(host, "CapAdd"))), || "capabilities were added".into())?;
    match kind {
        EngineKind::Docker => engine(caps(&list(host, "CapDrop")).iter().any(|c| c == "ALL"), || {
            "capabilities were not dropped".into()
        })?,
        EngineKind::Podman => {
            let own = libpod.ok_or_else(|| Refused::new("engine: Podman's own inspection is missing"))?;
            engine(
                within(caps(&list(own, "BoundingCaps"))) && within(caps(&list(own, "EffectiveCaps"))),
                || "capabilities were not dropped".into(),
            )?;
        }
    }
    engine(
        long(host.get("PidsLimit")).unwrap_or(0) > 0 && long(host.get("Memory")).unwrap_or(0) > 0,
        || "the process or memory limit was dropped".into(),
    )?;
    let user = inspect.get("Config").and_then(|c| c.get("User")).and_then(content);
    engine(user == spec.get("User").and_then(content), || "the user changed".into())?;
    verify_attachments(inspect, &wanted)
}

fn verify_attachments(inspect: &Value, wanted: &Value) -> Result<(), Refused> {
    // Podman reports a user-defined network as NetworkMode "bridge", so compare the attachments themselves.
    let mode = wanted.get("NetworkMode").and_then(content);
    let mut attached: Vec<String> = inspect
        .get("NetworkSettings")
        .and_then(|n| n.get("Networks"))
        .and_then(Value::as_object)
        .map_or_default(|n| n.keys().cloned().collect());
    attached.sort();
    if mode.as_deref() == Some("none") {
        engine(attached.is_empty() || attached == ["none"], || {
            "a network was attached".into()
        })?;
    } else {
        engine(attached.len() == 1 && Some(&attached[0]) == mode.as_ref(), || {
            format!("networks [{}] were attached", attached.join(", "))
        })?;
    }
    let got: Vec<&Value> = inspect
        .get("Mounts")
        .and_then(Value::as_array)
        .map_or_default(|m| m.iter().collect());
    let shown = |m: &Value, key: &str| {
        format!(
            "{}:{}",
            text(m, "Type").unwrap_or("null"),
            text(m, key).unwrap_or("null")
        )
    };
    let mut mounts: Vec<String> = got
        .iter()
        .filter(|m| !matches!(text(m, "Destination"), Some("/work" | "/tmp")))
        .map(|m| shown(m, "Destination"))
        .collect();
    mounts.sort();
    let asked: Vec<&Value> = wanted
        .get("Mounts")
        .and_then(Value::as_array)
        .map_or_default(|m| m.iter().collect());
    let mut expected: Vec<String> = asked.iter().map(|m| shown(m, "Target")).collect();
    expected.sort();
    engine(mounts == expected, || {
        format!("mounts differ from the request: [{}]", mounts.join(", "))
    })?;
    // A volume asked for read-only must be read-only as the engine runs it.
    for want in asked {
        if boolean(want.get("ReadOnly")) != Some(true) {
            continue;
        }
        let found = got.iter().find(|m| text(m, "Destination") == text(want, "Target"));
        engine(found.is_some_and(|m| boolean(m.get("RW")) == Some(false)), || {
            "the reader's volume is not read-only".into()
        })?;
    }
    Ok(())
}
