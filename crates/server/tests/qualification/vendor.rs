use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt as _, BufReader};
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runtime::{AgentRuntime, ImageBuild};
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_agents::tar::TarEntry;

use crate::contract::common::{EVIDENCE, MEANING, lock};

const BINARY: &str = "/vendorstub";

#[derive(Clone)]
pub(crate) struct Vendor {
    runtime: AgentRuntime,
    provider: String,
    image: String,
    canaries: Vec<String>,
    current: Arc<Mutex<Option<Arc<Service>>>>,
}

struct Service {
    process: ContainerProcess,
    url: String,
    lines: Arc<Mutex<Vec<Value>>>,
}

async fn keep(stdout: tokio::io::DuplexStream, lines: Arc<Mutex<Vec<Value>>>) {
    let mut reader = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        lock(&lines).extend(serde_json::from_str::<Value>(&line));
    }
}

impl Vendor {
    pub(crate) async fn build(
        runtime: &AgentRuntime,
        provider: &str,
        helpers: &Path,
        ca: &Path,
        canaries: &[String],
    ) -> Result<Self, String> {
        let read = |path: &Path| std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
        let architecture = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "amd64"
        };
        let entry = |path: &str, bytes, mode| TarEntry::new(path, bytes, mode).map_err(|e| e.0);
        let files = [
            entry(
                "vendorstub",
                Some(read(&helpers.join(format!("vendorstub-linux-{architecture}")))?),
                0o755,
            )?,
            entry("ca", None, 0o755)?,
            entry("ca/ca.pem", Some(read(&ca.join("ca.pem"))?), 0o444)?,
            entry("ca/ca-key.pem", Some(read(&ca.join("ca-key.pem"))?), 0o444)?,
            entry("profile", None, 0o755)?,
        ];
        let image = runtime
            .build_image(ImageBuild {
                tag: "localhost/wordperch-vendorstub:1",
                files: &files,
                user: "1000:1000",
                entrypoint: &[BINARY.to_owned()],
                labels: &BTreeMap::new(),
                from: "scratch",
            })
            .await
            .map_err(|e| e.message().to_owned())?;
        Ok(Self {
            runtime: runtime.clone(),
            provider: provider.to_owned(),
            image,
            canaries: canaries.to_vec(),
            current: Arc::default(),
        })
    }

    pub(crate) fn url(&self) -> Option<String> {
        lock(&self.current).as_ref().map(|service| service.url.clone())
    }

    pub(crate) async fn seed(&self, volume: &str, files: &Value) -> Result<(), String> {
        let mut run = Run::new(Role::Agent, &self.image, &["seed"], &self.provider);
        run.volume = Some(volume.to_owned());
        let process = self.runtime.start(&run).await.map_err(|e| e.message().to_owned())?;
        drop(process.write(files.to_string().as_bytes()).await);
        process.close_input().await;
        match process.wait().await {
            0 => Ok(()),
            code => Err(format!("The canary files could not be planted (exit {code})")),
        }
    }

    pub(crate) async fn open(&self, mode: &str) -> Result<(), String> {
        drop(self.close().await);
        let said = |e: wordperch_agents::Error| e.message().to_owned();
        let inside = self.runtime.internal_network(&self.provider).await.map_err(said)?;
        let outside = self.runtime.egress_network(&self.provider).await.map_err(said)?;
        let canaries = self.canaries.join(",");
        let arguments = [
            "serve",
            "-mode",
            mode,
            "-meaning",
            MEANING,
            "-evidence",
            EVIDENCE,
            "-canary",
            &canaries,
        ];
        let mut run = Run::new(Role::Proxy, &self.image, &arguments, &self.provider);
        run.network = Network::Outbound(outside);
        let process = self.runtime.start(&run).await.map_err(said)?;
        let lines = Arc::new(Mutex::new(Vec::new()));
        if let Some(stdout) = process.stdout() {
            tokio::spawn(keep(stdout, Arc::clone(&lines)));
        }
        self.runtime.connect(&inside, &process.container).await.map_err(said)?;
        let addresses = self.runtime.addresses(&process.container).await.map_err(said)?;
        let address = addresses.get(&inside).ok_or("The vendor stand-in has no address")?;
        let service = Arc::new(Service {
            url: format!("http://{address}:3128"),
            process,
            lines,
        });
        service.started().await?;
        *lock(&self.current) = Some(service);
        Ok(())
    }

    pub(crate) async fn says(&self, event: &str, within: Duration) -> bool {
        let Some(service) = lock(&self.current).clone() else {
            return false;
        };
        let said = async {
            while !lock(&service.lines).iter().any(|line| line["event"] == event) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(within, said).await.is_ok()
    }

    pub(crate) async fn close(&self) -> Vec<Value> {
        let service = lock(&self.current).take();
        let Some(service) = service else {
            return Vec::new();
        };
        tokio::time::sleep(Duration::from_millis(300)).await;
        service.process.destroy().await;
        lock(&service.lines).clone()
    }
}

impl Service {
    async fn started(&self) -> Result<(), String> {
        for _ in 0..200 {
            if lock(&self.lines).iter().any(|line| line["event"] == "start") {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Err("The vendor stand-in did not start".to_owned())
    }
}
