use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt as _, BufReader, DuplexStream};
use tokio::sync::{Mutex, oneshot};

use crate::Error;
use crate::host::lazy_image;
use crate::process::ContainerProcess;
use crate::runtime::{AgentRuntime, ImageBuild};
use crate::sandbox::{AGENT_USER, Network, Role, Run};
use crate::supervisor::{BoxFuture, ImageFn};
use crate::tar::TarEntry;

pub const PORT: u16 = 8090;
const BINARY: &str = "/bridge";
const LABEL: &str = "dev.wordperch.bridge.sha256";
const NO_PROXY: &str = "http://127.0.0.1:9";
const START: Duration = Duration::from_secs(30);

pub type AnswerFn = Arc<dyn Fn(String, String) -> BoxFuture<(u16, String)> + Send + Sync>;

#[derive(Deserialize)]
#[serde(untagged)]
enum Said {
    Asked {
        request: i64,
        authorization: String,
        body: String,
    },
    Event {
        event: String,
    },
}

#[derive(Serialize)]
struct Reply {
    request: i64,
    status: u16,
    body: String,
}

struct Open {
    process: Arc<ContainerProcess>,
    address: String,
}

pub struct Bridges {
    runtime: AgentRuntime,
    image: ImageFn,
    answer: AnswerFn,
    open: Mutex<HashMap<String, Open>>,
}

impl std::fmt::Debug for Bridges {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Bridges")
    }
}

impl Bridges {
    pub fn new(runtime: AgentRuntime, answer: AnswerFn) -> Self {
        let builder = runtime.clone();
        let image = lazy_image(move || {
            let runtime = builder.clone();
            async move {
                let bytes = crate::helpers::bundled(&runtime, "bridge", "tools bridge").await?;
                build(&runtime, bytes).await
            }
        });
        Self {
            runtime,
            image,
            answer,
            open: Mutex::default(),
        }
    }

    pub async fn address(&self, provider: &str) -> Result<String, Error> {
        let mut open = self.open.lock().await;
        if let Some(running) = open.get(provider).filter(|open| open.process.is_alive()) {
            return Ok(running.address.clone());
        }
        let started = self.start(provider).await?;
        let address = started.address.clone();
        open.insert(provider.to_owned(), started);
        Ok(address)
    }

    async fn start(&self, provider: &str) -> Result<Open, Error> {
        let network = self.runtime.internal_network(provider).await?;
        let mut run = Run::new(Role::Bridge, &(self.image)().await?, &[], provider);
        run.entrypoint = Some(vec![BINARY.to_owned()]);
        run.network = Network::internal(&network, NO_PROXY, Vec::new())?;
        run.memory_mib = 64;
        run.processes = 32;
        let process = Arc::new(self.runtime.start(&run).await?);
        drop(process.stderr());
        let (ready, started) = oneshot::channel();
        if let Some(out) = process.stdout() {
            tokio::spawn(relay(out, Arc::clone(&process), Arc::clone(&self.answer), ready));
        }
        if !matches!(tokio::time::timeout(START, started).await, Ok(Ok(()))) {
            process.destroy().await;
            return Err(Error::refused("The bridge to WordPerch's tools did not start"));
        }
        let addresses = self.runtime.addresses(&process.container).await?;
        let Some(address) = addresses.get(&network).cloned() else {
            process.destroy().await;
            return Err(Error::refused(
                "The bridge to WordPerch's tools has no internal address",
            ));
        };
        Ok(Open { process, address })
    }
}

async fn respond(process: &ContainerProcess, reply: &Reply) {
    if let Ok(mut line) = serde_json::to_string(reply) {
        line.push('\n');
        drop(process.write(line.as_bytes()).await);
    }
}

async fn relay(out: DuplexStream, process: Arc<ContainerProcess>, answer: AnswerFn, ready: oneshot::Sender<()>) {
    let mut ready = Some(ready);
    let mut lines = BufReader::new(out).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        match serde_json::from_str::<Said>(&line) {
            Ok(Said::Event { event }) if event == "start" => {
                if let Some(ready) = ready.take() {
                    let _ = ready.send(());
                }
            }
            Ok(Said::Asked {
                request,
                authorization,
                body,
            }) => {
                let (process, answered) = (Arc::clone(&process), answer(authorization, body));
                tokio::spawn(async move {
                    let (status, body) = answered.await;
                    respond(&process, &Reply { request, status, body }).await;
                });
            }
            Ok(Said::Event { .. }) | Err(_) => {}
        }
    }
    process.destroy().await;
}

async fn build(runtime: &AgentRuntime, bytes: Vec<u8>) -> Result<String, Error> {
    let digest = crate::sha256(&bytes);
    let files = [TarEntry::new(BINARY.trim_start_matches('/'), Some(bytes), 0x1ed)?];
    let tag = format!("localhost/wordperch-bridge:{}", &digest[..16]);
    let labels = BTreeMap::from([(LABEL.to_owned(), digest)]);
    runtime
        .build_image(ImageBuild {
            tag: &tag,
            files: &files,
            user: AGENT_USER,
            entrypoint: &[BINARY.to_owned()],
            labels: &labels,
            from: "scratch",
        })
        .await
}
