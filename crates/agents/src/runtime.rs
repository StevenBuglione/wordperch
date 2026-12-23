use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use regex::Regex;
use serde_json::{Value, json};

use crate::discovery::{EngineFacts, EngineStatus};
use crate::engine::{Engine, encode};
use crate::process::ContainerProcess;
use crate::recipes::document::Limits;
use crate::sandbox::{self, LABEL, OWNER, PREFIX, Role, Run};
use crate::{Error, Refused, matches, pattern};

pub(crate) mod claims;
mod images;
mod installation;
mod volumes;

pub use claims::{CLAIMED, Released};
pub use images::ImageBuild;
pub use installation::{Earlier, INSTALLATION, Installation};
pub use volumes::{UNPACK, VOLUME_KEY, Volumes, volume_key, volume_name};

static CONTAINER: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$"));
static PROVIDER: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[a-z][a-z0-9]{0,23}$"));

fn check_provider(provider: &str) -> Result<(), Refused> {
    if matches(&PROVIDER, provider) {
        Ok(())
    } else {
        Err(Refused::new("sandbox: provider names are lowercase letters and digits"))
    }
}

fn suffix() -> String {
    let mut bytes = [0u8; 6];
    let _ = getrandom::fill(&mut bytes);
    crate::hex(&bytes)
}

fn labels_of(value: Option<&Value>) -> BTreeMap<String, String> {
    value.and_then(Value::as_object).map_or_else(BTreeMap::new, |labels| {
        labels
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().map_or_else(String::new, str::to_owned)))
            .collect()
    })
}

async fn finished<T: Send + 'static>(
    work: impl Future<Output = Result<T, Error>> + Send + 'static,
) -> Result<T, Error> {
    tokio::spawn(work)
        .await
        .unwrap_or_else(|_| Err(Error::engine("Starting the container was interrupted")))
}

struct Unclaimed {
    process: Option<ContainerProcess>,
    tasks: tokio::runtime::Handle,
}

impl Unclaimed {
    fn new(process: ContainerProcess) -> Self {
        Self {
            process: Some(process),
            tasks: tokio::runtime::Handle::current(),
        }
    }

    fn claim(mut self) -> Result<ContainerProcess, Error> {
        self.process
            .take()
            .ok_or_else(|| Error::engine("The container was already claimed"))
    }
}

impl Drop for Unclaimed {
    fn drop(&mut self) {
        if let Some(process) = self.process.take() {
            self.tasks.spawn(async move { process.destroy().await });
        }
    }
}

pub type LimitsFn = Arc<dyn Fn(&str) -> Option<Limits> + Send + Sync>;

#[derive(Clone)]
pub struct AgentRuntime {
    status: EngineStatus,
    key: Vec<u8>,
    installation: Installation,
    limits: Option<LimitsFn>,
}

impl std::fmt::Debug for AgentRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentRuntime")
    }
}

impl AgentRuntime {
    pub fn new(status: EngineStatus, volume_key: &[u8], installation: &Installation) -> Result<Self, Refused> {
        if volume_key.len() < 16 {
            return Err(Refused::new("the volume key needs at least 16 bytes"));
        }
        Ok(Self {
            status,
            key: volume_key.to_vec(),
            installation: installation.clone(),
            limits: None,
        })
    }

    #[must_use]
    pub fn limited(mut self, limits: LimitsFn) -> Self {
        self.limits = Some(limits);
        self
    }

    fn within(&self, run: &Run) -> Run {
        let mut run = run.clone();
        if let Some(limits) = self.limits.as_ref().and_then(|limits| limits(&run.image)) {
            run.memory_mib = run.memory_mib.min(limits.memory_mib);
            run.processes = run.processes.min(limits.processes);
        }
        run
    }

    pub fn ready(&self) -> Result<(&EngineFacts, &Engine), Error> {
        match &self.status {
            EngineStatus::Ready { facts, engine } => Ok((facts, engine)),
            EngineStatus::Unavailable(reason) => Err(Error::refused(reason.clone())),
        }
    }

    pub fn platform(&self) -> Result<String, Error> {
        Ok(format!("linux/{}", self.ready()?.0.architecture))
    }

    fn api(&self) -> Result<&Engine, Error> {
        Ok(self.ready()?.1)
    }

    pub async fn stage(&self, container: &str, archive: Vec<u8>) -> Result<(), Error> {
        if !matches(&CONTAINER, container) {
            return Err(Error::refused("sandbox: not a container id"));
        }
        let path = format!("/containers/{container}/archive?path=%2Fwork");
        self.api()?.tar("PUT", &path, archive, &[200]).await.map(|_| ())
    }

    pub async fn connect(&self, network: &str, container: &str) -> Result<(), Error> {
        let body = json!({"Container": container});
        let path = format!("/networks/{network}/connect");
        self.api()?
            .call("POST", &path, Some(&body), &[200, 201, 204])
            .await
            .map(|_| ())
    }

    pub async fn addresses(&self, container: &str) -> Result<BTreeMap<String, String>, Error> {
        let found = self
            .api()?
            .json("GET", &format!("/containers/{container}/json"), None)
            .await?;
        let networks = found.pointer("/NetworkSettings/Networks").and_then(Value::as_object);
        Ok(networks
            .into_iter()
            .flatten()
            .map(|(name, n)| {
                let address = n.get("IPAddress").and_then(Value::as_str).unwrap_or("");
                (name.clone(), address.to_owned())
            })
            .collect())
    }

    pub async fn internal_network(&self, provider: &str) -> Result<String, Error> {
        self.network(provider, true).await
    }

    pub async fn egress_network(&self, provider: &str) -> Result<String, Error> {
        self.network(provider, false).await
    }

    async fn network(&self, provider: &str, internal: bool) -> Result<String, Error> {
        check_provider(provider)?;
        let owner = self.installation.id();
        let name = format!("{PREFIX}{provider}-{owner}-{}", if internal { "int" } else { "out" });
        let api = self.api()?;
        let existing = api.call("GET", &format!("/networks/{name}"), None, &[200, 404]).await?;
        if existing.status == 200 {
            let flag = match existing.json()?.get("Internal") {
                Some(Value::Bool(b)) => Some(*b),
                Some(Value::String(s)) if s == "true" || s == "false" => Some(s == "true"),
                _ => None,
            };
            if flag != Some(internal) {
                return Err(Error::refused(format!(
                    "sandbox: the network {name} exists with the wrong isolation"
                )));
            }
            return Ok(name);
        }
        let body = json!({"Name": name, "Driver": "bridge", "Internal": internal, "CheckDuplicate": true,
            "Labels": {LABEL: "network", format!("{LABEL}.provider"): provider, OWNER: owner}});
        api.call("POST", "/networks/create", Some(&body), &[200, 201]).await?;
        Ok(name)
    }

    pub async fn start(&self, run: &Run) -> Result<ContainerProcess, Error> {
        let (runtime, run) = (self.clone(), run.clone());
        let started = finished(async move { runtime.launch(&run).await.map(Unclaimed::new) }).await?;
        started.claim()
    }

    pub async fn start_once(
        &self,
        run: &Run,
        ready: impl Future<Output = Result<(), Error>> + Send + 'static,
    ) -> Result<ContainerProcess, Error> {
        let (runtime, run) = (self.clone(), run.clone());
        let started = finished(async move {
            let (made, ready) = tokio::join!(runtime.create(&run), ready);
            let id = made?;
            if let Err(failure) = ready {
                runtime.discard(&id).await;
                return Err(failure);
            }
            runtime.launched(id).await.map(Unclaimed::new)
        });
        started.await?.claim()
    }

    async fn launch(&self, run: &Run) -> Result<ContainerProcess, Error> {
        let id = self.create(run).await?;
        self.launched(id).await
    }

    async fn launched(&self, id: String) -> Result<ContainerProcess, Error> {
        let started = async {
            let api = self.api()?;
            let attached = api.attach(&id).await?;
            api.call("POST", &format!("/containers/{id}/start"), None, &[204, 304])
                .await?;
            Ok::<_, Error>(ContainerProcess::new(api.clone(), id.clone(), attached))
        };
        match started.await {
            Ok(process) => Ok(process),
            Err(failure) => {
                self.discard(&id).await;
                Err(failure)
            }
        }
    }

    async fn run_to_end(&self, run: &Run, limit: Duration) -> Result<i64, Error> {
        let (runtime, run) = (self.clone(), run.clone());
        finished(async move { runtime.whole_run(&run, limit).await }).await
    }

    async fn whole_run(&self, run: &Run, limit: Duration) -> Result<i64, Error> {
        let id = self.create(run).await?;
        let ran = async {
            let api = self.api()?;
            api.call("POST", &format!("/containers/{id}/start"), None, &[204, 304])
                .await?;
            let path = format!("/containers/{id}/wait");
            let reply = api.call_for("POST", &path, None, crate::engine::OK, limit).await?;
            reply
                .json()?
                .get("StatusCode")
                .and_then(Value::as_i64)
                .ok_or_else(|| Error::engine("The engine did not say how the container ended"))
        };
        let code = ran.await;
        self.discard(&id).await;
        code
    }

    pub async fn create(&self, run: &Run) -> Result<String, Error> {
        check_provider(&run.provider)?;
        let spec = sandbox::owned(sandbox::spec(&self.within(run)), self.installation.id());
        sandbox::check(&spec, run.role)?;
        let name = format!("{PREFIX}{}-{}-{}", run.provider, run.role.name(), suffix());
        let api = self.api()?;
        let created = api
            .call(
                "POST",
                &format!("/containers/create?name={name}"),
                Some(&spec),
                &[200, 201],
            )
            .await?
            .json()?;
        let id = created
            .get("Id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| Error::engine("The engine created no container"))?;
        if let Err(failure) = self.read_back(&id, &spec).await {
            self.discard(&id).await;
            return Err(failure);
        }
        Ok(id)
    }

    async fn read_back(&self, id: &str, spec: &Value) -> Result<(), Error> {
        let api = self.api()?;
        let own = api.raw("GET", &format!("/v4.0.0/libpod/containers/{id}/json")).await?;
        if own.status != 200 {
            return Err(Error::refused("engine: Podman did not describe the container"));
        }
        let inspect = api.json("GET", &format!("/containers/{id}/json"), None).await?;
        sandbox::verify(&inspect, spec, &own.json()?)?;
        Ok(())
    }

    async fn discard(&self, id: &str) {
        if let Ok(api) = self.api() {
            let path = format!("/containers/{id}?force=1&v=1");
            drop(api.call("DELETE", &path, None, &[200, 204, 404, 409]).await);
        }
    }

    pub async fn count(&self, provider: &str, role: Role) -> Result<usize, Error> {
        check_provider(provider)?;
        let name = role.name();
        let filter = encode(&format!(
            "{{\"label\":[\"{LABEL}={name}\",\"{LABEL}.provider={provider}\",\"{OWNER}={}\"]}}",
            self.installation.id()
        ));
        let found = self
            .api()?
            .json("GET", &format!("/containers/json?all=1&filters={filter}"), None)
            .await?;
        Ok(found
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| {
                let labels = labels_of(c.get("Labels"));
                labels.get(LABEL).map(String::as_str) == Some(name)
                    && labels.get(&format!("{LABEL}.provider")).map(String::as_str) == Some(provider)
                    && self.installation.owns(&labels) == Some(true)
            })
            .count())
    }
}
