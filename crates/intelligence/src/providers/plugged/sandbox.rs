use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use wordperch_agents::Error;
use wordperch_agents::images::{PROGRAM_LABEL, SHA256_LABEL};
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_harness_api::{Loaded, Supplied, Supply};

use super::unavailable;
use crate::harness::Program;
use crate::providers::Failure;
use crate::providers::hosting::Hosting;

pub(super) const BINARY: &str = "/opt/agent/program";

pub(super) struct Sandbox {
    runtime: AgentRuntime,
    image: String,
    sha256: String,
    volume: String,
    proxy: String,
    prepare: String,
    reader: String,
    direct: Vec<String>,
    runs: Arc<AgentRuns>,
    supplied: Arc<Supplied>,
    pub(super) loaded: Arc<Loaded>,
}

pub(super) fn environment(supply: &Supply) -> BTreeMap<String, String> {
    let kept = [
        ("HOME", "/profile"),
        ("TMPDIR", "/tmp"),
        ("PATH", "/var/empty"),
        ("LANG", "C.UTF-8"),
        ("LD_LIBRARY_PATH", "/lib"),
        ("SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt"),
    ];
    let mut variables = supply.environment.clone();
    variables.extend(kept.map(|(name, value)| (name.to_owned(), value.to_owned())));
    variables
}

pub(super) fn run(supply: &Supply, image: &str, arguments: &[String], provider: &str) -> Run {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mut run = Run::new(Role::Agent, image, &arguments, provider);
    run.entrypoint = Some(vec![BINARY.to_owned()]);
    run.environment = environment(supply);
    run.memory_mib = supply.limits.memory_mib;
    run.processes = supply.limits.processes;
    run
}

impl Sandbox {
    pub(super) async fn open(
        hosting: &Hosting,
        supplied: &Arc<Supplied>,
        reader: &str,
        create: bool,
    ) -> Result<Option<Self>, Error> {
        let id = &supplied.id;
        let runtime = hosting.runtime()?.clone();
        if !create && !runtime.has_volume(id, reader).await? {
            return Ok(None);
        }
        let facts = hosting.verified(id).await?;
        let loaded = hosting.harness(id).await?;
        let proxy = hosting.proxy(id).await?;
        let prepare = hosting.prepare().await?;
        let volume = runtime.volume(id, reader, &prepare).await?;
        Ok(Some(Self {
            runtime,
            image: facts.image,
            sha256: facts.sha256,
            volume,
            proxy,
            prepare,
            reader: reader.to_owned(),
            direct: Vec::new(),
            runs: Arc::clone(&hosting.runs),
            supplied: Arc::clone(supplied),
            loaded,
        }))
    }

    pub(super) fn reach(&mut self, address: &str) {
        self.direct = vec![address.to_owned()];
    }

    pub(super) async fn remove_volume(&self) -> Result<(), Error> {
        self.runtime.remove_volume(&self.supplied.id, &self.reader).await
    }

    pub(super) fn image(&self) -> &str {
        &self.image
    }

    pub(super) async fn configure(&self) -> Result<(), Failure> {
        let files = &self.supplied.supply.files;
        if files.is_empty() {
            return Ok(());
        }
        let written: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(path, fields)| (path.clone(), serde_json::to_vec(fields).unwrap_or_default()))
            .collect();
        let id = &self.supplied.id;
        let placed = self.runtime.place_files(id, &self.reader, &self.prepare, &written);
        placed.await.map_err(|failure| {
            self.runs.refused(id, "settings", failure.message());
            unavailable(failure.message())
        })
    }

    async fn launch(&self, arguments: &[String]) -> Result<ContainerProcess, Error> {
        let id = self.supplied.id.as_str();
        let labels = self.runtime.labels(&self.image).await?;
        let labelled = |label: &str| labels.get(label).map(String::as_str);
        if labelled(PROGRAM_LABEL) != Some(id) || labelled(SHA256_LABEL) != Some(&self.sha256) {
            return Err(Error::refused("The image does not hold the verified program"));
        }
        let network = self.runtime.internal_network(id).await?;
        let mut run = run(&self.supplied.supply, &self.image, arguments, id);
        run.network = Network::internal(&network, &self.proxy, self.direct.clone())?;
        run.volume = Some(self.volume.clone());
        self.runtime.start(&run).await
    }

    pub(super) async fn start(&self, kind: &str, arguments: &[String]) -> Result<Started, Failure> {
        let id = &self.supplied.id;
        match self.launch(arguments).await {
            Ok(process) => {
                let process = Arc::new(process);
                let handle = self.runs.started(id, kind);
                let (runs, watched) = (Arc::clone(&self.runs), Arc::clone(&process));
                tokio::spawn(async move {
                    let code = watched.wait().await;
                    runs.exited(&handle, Some(code));
                });
                Ok(Started(process))
            }
            Err(failure) => {
                self.runs.refused(id, kind, failure.message());
                Err(unavailable(failure.message()))
            }
        }
    }
}

pub(super) struct Started(pub(super) Arc<ContainerProcess>);

impl Started {
    pub(super) fn driven(&self) -> Program {
        Program {
            process: Arc::clone(&self.0),
            secrets: Vec::new(),
        }
    }

    pub(super) async fn ended(&self, limit: Duration) -> Option<i64> {
        for stream in [self.0.stdout(), self.0.stderr()].into_iter().flatten() {
            tokio::spawn(crate::providers::lines::all(stream, 0));
        }
        self.0.close_input().await;
        self.0.wait_for(limit).await.filter(|code| *code == 0)
    }

    pub(super) async fn close(&self) {
        self.0.destroy().await;
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        if self.0.is_alive()
            && let Ok(handle) = tokio::runtime::Handle::try_current()
        {
            let process = Arc::clone(&self.0);
            handle.spawn(async move { process.destroy().await });
        }
    }
}
