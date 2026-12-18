//! WordPerch's egress proxy for one provider (#154, #176): the only container on both the
//! provider's internal network and its egress network, running the Go helper built from `tools/dev/opencode/egress`.
//! Agents reach the internet only through its URL. The proxy only tunnels CONNECT to port 443 and never terminates
//! TLS, so its log holds hosts and decisions, never content.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;
use serde_json::Value;
use tokio::io::AsyncBufReadExt as _;

use crate::process::ContainerProcess;
use crate::runtime::AgentRuntime;
use crate::sandbox::{Network, Role, Run};
use crate::tar::TarEntry;
use crate::{Error, Refused};

pub const PORT: u16 = 3128;
/// How many recent log lines a proxy keeps.
pub const KEEP: usize = 1000;
pub const USER: &str = "65534:65534";
pub const LABEL: &str = "dev.wordperch.egress.sha256";

#[allow(clippy::expect_used, reason = "fixed patterns")]
static HOST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+$")
        .expect("pattern")
});
#[allow(clippy::expect_used, reason = "fixed patterns")]
static IPV4: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[0-9]{1,3}(\\.[0-9]{1,3}){3}$").expect("pattern"));

/// One line of the proxy's log: when, what was asked for, what it decided and, when admitted, which mode admitted
/// it (`allowlist` or `open`). `close` lines carry the request's id and the bytes tunnelled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EgressEvent {
    pub event: String,
    pub host: Option<String>,
    pub port: Option<String>,
    pub decision: Option<String>,
    pub reason: Option<String>,
    pub mode: Option<String>,
    pub id: Option<i64>,
    pub time: Option<String>,
    pub provider: Option<String>,
    pub method: Option<String>,
    pub up: Option<i64>,
    pub down: Option<i64>,
}

impl EgressEvent {
    /// One JSON log line, or `None` when it is not one. Each value is read as its primitive content: a string's text,
    /// or a number's or a boolean's literal.
    pub fn parse(line: &str, provider: Option<&str>) -> Option<Self> {
        let json: Value = serde_json::from_str(line).ok()?;
        let object = json.as_object()?;
        let text = |key: &str| match object.get(key)? {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        };
        let number = |key: &str| text(key).and_then(|t| t.parse::<i64>().ok());
        Some(Self {
            event: text("event")?,
            host: text("host"),
            port: text("port"),
            decision: text("decision"),
            reason: text("reason"),
            mode: text("mode"),
            id: number("id"),
            time: text("time"),
            provider: provider.map(str::to_owned),
            method: text("method"),
            up: number("up"),
            down: number("down"),
        })
    }
}

/// Which hosts the proxy lets an agent reach on port 443: `hosts`, where `*.example.com` admits names below
/// `example.com` but not itself, and any other public name too when the owner turned on open web access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EgressPolicy {
    pub hosts: Vec<String>,
    pub open_web: bool,
}

impl EgressPolicy {
    pub fn new(hosts: Vec<String>, open_web: bool) -> Result<Self, Refused> {
        if hosts.is_empty() && !open_web {
            return Err(Refused::new("an egress policy needs hosts or open web access"));
        }
        let numeric = |h: &String| {
            h.rsplit('.')
                .next()
                .is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()))
        };
        if !hosts.iter().all(|h| HOST.is_match(h) && !numeric(h)) {
            return Err(Refused::new("egress hosts must be lowercase host names"));
        }
        Ok(Self { hosts, open_web })
    }

    /// The proxy's arguments for this policy.
    pub fn arguments(&self) -> Vec<String> {
        let mut arguments = Vec::new();
        if !self.hosts.is_empty() {
            arguments.extend(["-allow".to_owned(), self.hosts.join(",")]);
        }
        if self.open_web {
            arguments.push("-open".to_owned());
        }
        arguments
    }
}

/// What a proxy's log listener receives.
pub type Listener = Arc<dyn Fn(&EgressEvent) + Send + Sync>;

/// A running proxy. [`EgressProxy::close`] stops and removes it.
pub struct EgressProxy {
    pub provider: String,
    pub url: String,
    process: Arc<ContainerProcess>,
    log: Arc<Mutex<VecDeque<EgressEvent>>>,
}

impl std::fmt::Debug for EgressProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EgressProxy({})", self.provider)
    }
}

impl EgressProxy {
    fn new(provider: &str, url: String, process: ContainerProcess, listener: Listener) -> Self {
        let process = Arc::new(process);
        let log = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(stdout) = process.stdout() {
            let (log, provider) = (Arc::clone(&log), provider.to_owned());
            tokio::spawn(async move {
                let mut lines = tokio::io::BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Some(event) = EgressEvent::parse(&line, Some(&provider)) else {
                        continue;
                    };
                    {
                        let mut kept = log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        kept.push_back(event.clone());
                        while kept.len() > KEEP {
                            kept.pop_front();
                        }
                    }
                    listener(&event);
                }
            });
        }
        Self {
            provider: provider.to_owned(),
            url,
            process,
            log,
        }
    }

    /// The recent lines the proxy reported, oldest first.
    pub fn events(&self) -> Vec<EgressEvent> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .cloned()
            .collect()
    }

    pub fn running(&self) -> bool {
        self.process.is_alive()
    }

    pub fn container(&self) -> &str {
        &self.process.container
    }

    pub async fn close(&self) {
        self.process.destroy().await;
    }
}

/// Builds the proxy image from a static build of `tools/dev/opencode/egress`, `FROM scratch` with nothing else in
/// it. The tag and the `dev.wordperch.egress.sha256` label carry the binary's digest.
pub async fn build_image(runtime: &AgentRuntime, bytes: &[u8]) -> Result<String, Error> {
    let digest = crate::sha256(bytes);
    let tag = format!("localhost/wordperch-egress:{}", &digest[..16]);
    let files = [TarEntry::new("egress", Some(bytes.to_vec()), 0x1ed)?];
    let labels = BTreeMap::from([(LABEL.to_owned(), digest)]);
    runtime
        .build_image(&tag, &files, USER, &["/egress".to_owned()], &labels, "scratch")
        .await
}

/// Builds the proxy image from the helper that ships with the server for the engine's architecture.
pub async fn build_bundled_image(runtime: &AgentRuntime) -> Result<String, Error> {
    let bytes = crate::helpers::bundled(runtime, "egress", "egress proxy").await?;
    build_image(runtime, &bytes).await
}

/// Starts `provider`'s proxy from `image`: on the egress network, joined to the internal one, whose address there
/// becomes the agents' `HTTPS_PROXY`.
pub async fn start(
    runtime: &AgentRuntime,
    provider: &str,
    image: &str,
    policy: &EgressPolicy,
    listener: Listener,
) -> Result<EgressProxy, Error> {
    let internal = runtime.internal_network(provider).await?;
    let outbound = runtime.egress_network(provider).await?;
    let mut arguments = vec!["-listen".to_owned(), format!(":{PORT}")];
    arguments.extend(policy.arguments());
    let mut run = Run::new(Role::Proxy, image, &[], provider);
    run.command = arguments;
    run.entrypoint = Some(vec!["/egress".to_owned()]);
    run.network = Network::Outbound(outbound.clone());
    USER.clone_into(&mut run.user);
    run.memory_mib = 64;
    run.processes = 64;
    let process = runtime.start(&run).await?;
    let joined = async {
        process.close_input().await;
        runtime.connect(&internal, &process.container).await?;
        let addresses = runtime.addresses(&process.container).await?;
        let names: Vec<&String> = addresses.keys().collect();
        let mut wanted = vec![&internal, &outbound];
        wanted.sort();
        if names != wanted {
            let shown: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            return Err(Error::refused(format!(
                "engine: the proxy is on networks [{}]",
                shown.join(", ")
            )));
        }
        let address = addresses.get(&internal).cloned().unwrap_or_default();
        if !IPV4.is_match(&address) {
            return Err(Error::refused("engine: the proxy has no internal address"));
        }
        Ok(format!("http://{address}:{PORT}"))
    };
    match joined.await {
        Ok(url) => Ok(EgressProxy::new(provider, url, process, listener)),
        Err(failure) => {
            process.destroy().await;
            Err(failure)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helpers_log_lines_parse_into_events() {
        let line = r#"{"time":"2026-12-17T10:00:00Z","event":"open","id":7,"method":"CONNECT","host":"example.com","port":"443","decision":"deny","reason":"not allowed"}"#;
        let event = EgressEvent::parse(line, Some("claude")).unwrap();
        assert_eq!(event.id, Some(7));
        assert_eq!(event.decision.as_deref(), Some("deny"));
        assert_eq!(event.provider.as_deref(), Some("claude"));
        assert!(EgressEvent::parse("{\"host\":\"x\"}", None).is_none());
        assert!(EgressEvent::parse("not json", None).is_none());
    }

    #[test]
    fn a_policy_takes_host_names_only() {
        let policy = EgressPolicy::new(vec!["openrouter.ai".into(), "*.claude.ai".into()], true).unwrap();
        assert_eq!(policy.arguments(), ["-allow", "openrouter.ai,*.claude.ai", "-open"]);
        assert!(EgressPolicy::new(vec![], false).is_err());
        assert!(EgressPolicy::new(vec!["10.0.0.1".into()], false).is_err());
        assert!(EgressPolicy::new(vec!["Example.com".into()], false).is_err());
        assert_eq!(EgressPolicy::new(vec![], true).unwrap().arguments(), ["-open"]);
    }
}
