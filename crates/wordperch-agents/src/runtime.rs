//! The one way WordPerch starts an agent program (Kotlin `AgentRuntime`, #154). Every container passes
//! [`sandbox::check`] before it exists and [`sandbox::verify`] after the engine creates it, or it is removed
//! unstarted. Without a usable engine nothing starts: there is no host-process fallback.
//!
//! Each reader has a volume of their own per provider, named from a keyed digest of the reader so the engine's lists
//! never show who it belongs to. A networked agent sits on an internal network whose only way out is the egress
//! proxy. Images are local: the runtime never pulls one.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use hmac::{KeyInit as _, Mac as _};
use regex::Regex;
use serde_json::{Value, json};

use crate::discovery::{EngineFacts, EngineKind, EngineStatus};
use crate::engine::{Engine, encode, quote};
use crate::process::ContainerProcess;
use crate::sandbox::{self, LABEL, PREFIX, PROFILE, Role, Run};
use crate::tar::{self, TarEntry};
use crate::{Error, Refused};

#[allow(clippy::expect_used, reason = "fixed patterns")]
static PINNED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[a-z0-9][a-z0-9._/-]{0,200}@sha256:[0-9a-f]{64}$").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed patterns")]
static IMAGE_REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(?:[a-z0-9][a-z0-9._/-]{0,200}(:[A-Za-z0-9._-]{1,128})?(@sha256:[0-9a-f]{64})?|sha256:[0-9a-f]{64})$")
        .expect("pattern")
});
#[allow(clippy::expect_used, reason = "fixed patterns")]
static CONTAINER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed patterns")]
static PROVIDER: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9]{0,23}$").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed patterns")]
static LABEL_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9.-]{1,80}$").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed patterns")]
static LABEL_VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Za-z0-9._-]{1,80}$").expect("pattern"));

/// The name of the file in the state folder whose key names readers' volumes.
pub const VOLUME_KEY: &str = "agent-volume.key";

/// The key that names readers' volumes, kept so a restart finds the same volumes (Kotlin `AgentClaude.volumeKey`):
/// 32 random bytes, created once, owner-only. A link or a file of another size is refused.
pub fn volume_key(state: &Path) -> Result<Vec<u8>, Error> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let file = state.join(VOLUME_KEY);
    if std::fs::symlink_metadata(&file).is_err() {
        let _ = std::fs::create_dir_all(state);
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|_| Error::refused("No random numbers"))?;
        let created = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file);
        if let Ok(mut created) = created {
            use std::io::Write as _;
            let _ = created.write_all(&key);
        }
    }
    let damaged = || Error::refused("The agent volume key in the state folder is damaged");
    let meta = std::fs::symlink_metadata(&file).map_err(|_| damaged())?;
    if meta.file_type().is_symlink() || meta.len() != 32 {
        return Err(damaged());
    }
    std::fs::read(&file).map_err(|_| damaged())
}

fn check_provider(provider: &str) -> Result<(), Refused> {
    if PROVIDER.is_match(provider) {
        Ok(())
    } else {
        Err(Refused::new("sandbox: provider names are lowercase letters and digits"))
    }
}

fn check_reference(reference: &str) -> Result<(), Refused> {
    if IMAGE_REFERENCE.is_match(reference) && !reference.contains("..") {
        Ok(())
    } else {
        Err(Refused::new("sandbox: not an image reference"))
    }
}

/// The name of `reader`'s volume for `provider` under `key`: stable for one key, and reveals nothing of the reader.
pub fn volume_name(key: &[u8], provider: &str, reader: &str) -> Result<String, Refused> {
    check_provider(provider)?;
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(key)
        .map_err(|_| Refused::new("the volume key needs at least 16 bytes"))?;
    mac.update(format!("{provider}\0{reader}").as_bytes());
    let digest = mac.finalize().into_bytes();
    Ok(format!("{PREFIX}{provider}-{}", crate::hex(&digest[..16])))
}

fn suffix() -> String {
    let mut bytes = [0u8; 6];
    let _ = getrandom::fill(&mut bytes);
    crate::hex(&bytes)
}

fn image_id(id: &str) -> String {
    if id.starts_with("sha256:") {
        id.to_owned()
    } else {
        format!("sha256:{id}")
    }
}

fn labels_of(value: Option<&Value>) -> BTreeMap<String, String> {
    value.and_then(Value::as_object).map_or_else(BTreeMap::new, |labels| {
        labels
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().map_or_else(String::new, str::to_owned)))
            .collect()
    })
}

/// The agent runtime over one engine status. `Clone` shares the engine connection.
#[derive(Clone)]
pub struct AgentRuntime {
    status: EngineStatus,
    key: Vec<u8>,
}

impl std::fmt::Debug for AgentRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentRuntime")
    }
}

impl AgentRuntime {
    /// `volume_key` is the server's own secret for volume names; keep it stable or readers lose their sign-ins.
    pub fn new(status: EngineStatus, volume_key: &[u8]) -> Result<Self, Refused> {
        if volume_key.len() < 16 {
            return Err(Refused::new("the volume key needs at least 16 bytes"));
        }
        Ok(Self {
            status,
            key: volume_key.to_vec(),
        })
    }

    /// The engine to use, or the reason nothing can start.
    pub fn ready(&self) -> Result<(&EngineFacts, &Engine), Error> {
        match &self.status {
            EngineStatus::Ready { facts, engine, .. } => Ok((facts, engine)),
            EngineStatus::Unavailable(reason) => Err(Error::refused(reason.clone())),
        }
    }

    fn api(&self) -> Result<&Engine, Error> {
        Ok(self.ready()?.1)
    }

    fn kind(&self) -> Result<EngineKind, Error> {
        Ok(self.ready()?.0.kind)
    }

    /// The local image id for `reference`. A missing image is refused; nothing is downloaded.
    pub async fn image(&self, reference: &str) -> Result<String, Error> {
        check_reference(reference)?;
        let reply = self
            .api()?
            .call("GET", &format!("/images/{reference}/json"), None, &[200, 404])
            .await?;
        if reply.status == 404 {
            return Err(Error::refused(format!("The image {reference} is not on this server")));
        }
        let id = reply.json()?.get("Id").and_then(Value::as_str).unwrap_or("").to_owned();
        Ok(image_id(&id))
    }

    /// The labels of a local image, for checking what it was built from.
    pub async fn labels(&self, image: &str) -> Result<BTreeMap<String, String>, Error> {
        check_reference(image)?;
        let found = self.api()?.json("GET", &format!("/images/{image}/json"), None).await?;
        Ok(labels_of(found.get("Config").and_then(|c| c.get("Labels"))))
    }

    /// The name of `reader`'s volume for `provider`.
    pub fn volume_name(&self, provider: &str, reader: &str) -> Result<String, Refused> {
        volume_name(&self.key, provider, reader)
    }

    /// `reader`'s volume for `provider`, created and given to the agent's user on first use. `image` is a local
    /// image id whose `/bin/sh` runs only the fixed ownership step.
    pub async fn volume(&self, provider: &str, reader: &str, image: &str) -> Result<String, Error> {
        let name = self.volume_name(provider, reader)?;
        let api = self.api()?;
        if api
            .call("GET", &format!("/volumes/{name}"), None, &[200, 404])
            .await?
            .status
            == 200
        {
            return Ok(name);
        }
        let body = json!({"Name": name, "Labels": {LABEL: "volume", format!("{LABEL}.provider"): provider}});
        api.call("POST", "/volumes/create", Some(&body), &[200, 201]).await?;
        let mut run = Run::new(Role::Prepare, image, &[], provider);
        run.volume = Some(name.clone());
        run.memory_mib = 64;
        run.processes = 16;
        let prepared = match self.run_to_end(&run, Duration::from_secs(60)).await {
            Ok(0) => Ok(name),
            Ok(code) => Err(Error::refused(format!(
                "sandbox: the reader's volume could not be prepared ({code})"
            ))),
            Err(failure) => Err(failure),
        };
        if prepared.is_err() {
            let _ = self.remove_volume(provider, reader).await;
        }
        prepared
    }

    /// Whether `reader` has a volume for `provider`.
    pub async fn has_volume(&self, provider: &str, reader: &str) -> Result<bool, Error> {
        let name = self.volume_name(provider, reader)?;
        let reply = self
            .api()?
            .call("GET", &format!("/volumes/{name}"), None, &[200, 404])
            .await?;
        Ok(reply.status == 200)
    }

    /// Creates `reader`'s volume for `provider` holding `archive`, unpacked inside the sandbox by the agent's own
    /// user (`image` has `/bin/tar`). An existing volume is never overwritten.
    pub async fn import_volume(
        &self,
        provider: &str,
        reader: &str,
        image: &str,
        archive: &[u8],
    ) -> Result<String, Error> {
        if self.has_volume(provider, reader).await? {
            return Err(Error::refused("sandbox: the reader already has a volume"));
        }
        let name = self.volume(provider, reader, image).await?;
        let filled = self.fill(provider, image, &name, archive).await;
        if filled.is_err() {
            let _ = self.remove_volume(provider, reader).await;
        }
        filled.map(|()| name)
    }

    async fn fill(&self, provider: &str, image: &str, volume: &str, archive: &[u8]) -> Result<(), Error> {
        use tokio::io::AsyncReadExt as _;
        let mut run = Run::new(Role::Agent, image, &["-x", "-f", "-", "-C", PROFILE], provider);
        run.entrypoint = Some(vec!["/bin/tar".into()]);
        run.volume = Some(volume.to_owned());
        run.memory_mib = 128;
        run.processes = 16;
        let process = self.start(&run).await?;
        let mut stderr = process.stderr();
        let _ = process.write(archive).await;
        process.close_input().await;
        let mut failure = Vec::new();
        if let Some(stderr) = stderr.as_mut() {
            let _ = stderr.take(4096).read_to_end(&mut failure).await;
        }
        if process.wait_for(Duration::from_secs(120)).await == Some(0) {
            return Ok(());
        }
        process.destroy().await;
        let text = crate::take(&String::from_utf8_lossy(&failure), 300);
        Err(Error::refused(format!(
            "sandbox: the volume could not be filled: {text}"
        )))
    }

    /// Reads the regular file at `path` (relative to the volume) from `reader`'s volume for `provider`, or `None`
    /// when there is none. Nothing runs: the archive API reads it through a created, never-started container.
    pub async fn read_file(
        &self,
        provider: &str,
        reader: &str,
        image: &str,
        path: &str,
        limit: usize,
    ) -> Result<Option<Vec<u8>>, Error> {
        if path.is_empty() || path.starts_with('/') || path.split('/').any(|p| p == ".." || p.is_empty()) {
            return Err(Error::refused("bad path"));
        }
        if !self.has_volume(provider, reader).await? {
            return Ok(None);
        }
        let mut run = Run::new(Role::Agent, image, &[], provider);
        run.volume = Some(self.volume_name(provider, reader)?);
        run.memory_mib = 64;
        run.processes = 16;
        let id = self.create(&run).await?;
        let read = self.read_archive(&id, path, limit).await;
        self.discard(&id).await;
        read
    }

    async fn read_archive(&self, id: &str, path: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
        let target = encode(&format!("{PROFILE}/{path}"));
        let reply = self
            .api()?
            .call(
                "GET",
                &format!("/containers/{id}/archive?path={target}"),
                None,
                &[200, 404],
            )
            .await?;
        if reply.status == 404 {
            return Ok(None);
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut files = tar::read(&reply.body, limit)?;
        if files.len() != 1 {
            return Err(Error::refused("sandbox: expected one file"));
        }
        let file = files.remove(0);
        if file.path.trim_start_matches(['.', '/']) != name {
            return Err(Error::refused("sandbox: the engine returned another file"));
        }
        Ok(Some(file.bytes))
    }

    /// Builds a local image from `files` alone (`FROM scratch`, or a pinned base already on the engine), so nothing
    /// is downloaded. Files keep their modes and belong to root; the image runs as `user`. Returns the image id.
    pub async fn build_image(
        &self,
        tag: &str,
        files: &[TarEntry],
        user: &str,
        entrypoint: &[String],
        labels: &BTreeMap<String, String>,
        from: &str,
    ) -> Result<String, Error> {
        let last = tag.rsplit('/').next().unwrap_or(tag);
        if !IMAGE_REFERENCE.is_match(tag) || tag.contains("..") || !last.contains(':') {
            return Err(Error::refused("sandbox: not an image tag"));
        }
        if from != "scratch" {
            if !PINNED.is_match(from) {
                return Err(Error::refused("sandbox: a base image must be pinned by digest"));
            }
            self.image(from).await?;
        }
        let mut containerfile = format!("FROM {from}\nCOPY rootfs/ /\nUSER {user}\n");
        let mut all = labels.clone();
        all.insert(LABEL.to_owned(), "image".to_owned());
        for (k, v) in &all {
            let _ = writeln!(containerfile, "LABEL {}={}", quote(k), quote(v));
        }
        let entry: Vec<String> = entrypoint.iter().map(|e| quote(e)).collect();
        let _ = writeln!(containerfile, "ENTRYPOINT [{}]", entry.join(","));
        let mut entries = vec![
            TarEntry::new("Containerfile", Some(containerfile.into_bytes()), 0x1a4)?,
            TarEntry::new("rootfs", None, 0x1ed)?,
        ];
        for file in files {
            entries.push(TarEntry::new(
                &format!("rootfs/{}", file.path),
                file.bytes.clone(),
                file.mode,
            )?);
        }
        let query = format!("t={}&dockerfile=Containerfile&rm=1&forcerm=1&pull=0", encode(tag));
        let reply = self
            .api()?
            .tar(
                "POST",
                &format!("/build?{query}"),
                tar::write(&entries),
                crate::engine::OK,
            )
            .await?;
        for line in reply.text().lines().map(str::trim).filter(|l| l.starts_with('{')) {
            let Ok(event) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if let Some(error) = event.get("error") {
                let text = crate::take(&error.to_string(), 300);
                return Err(Error::engine(format!("The image build failed: {text}")));
            }
        }
        self.image(tag).await
    }

    /// Local images carrying `label` with `value`, as their ids.
    pub async fn images(&self, label: &str, value: &str) -> Result<Vec<String>, Error> {
        if !LABEL_NAME.is_match(label) || !LABEL_VALUE.is_match(value) {
            return Err(Error::refused("sandbox: not a label"));
        }
        let filter = encode(&format!("{{\"label\":[\"{label}={value}\"]}}"));
        let found = self
            .api()?
            .json("GET", &format!("/images/json?filters={filter}"), None)
            .await?;
        Ok(found
            .as_array()
            .into_iter()
            .flatten()
            .filter(|image| labels_of(image.get("Labels")).get(label).map(String::as_str) == Some(value))
            .filter_map(|image| image.get("Id").and_then(Value::as_str).map(image_id))
            .collect())
    }

    /// Removes a local image WordPerch built. False when a container still uses it. Never forced.
    pub async fn remove_image(&self, image: &str) -> Result<bool, Error> {
        check_reference(image)?;
        if self.labels(image).await?.get(LABEL).map(String::as_str) != Some("image") {
            return Err(Error::refused(format!("sandbox: WordPerch did not build {image}")));
        }
        let reply = self
            .api()?
            .call("DELETE", &format!("/images/{image}"), None, &[200, 404, 409])
            .await?;
        Ok(reply.status != 409)
    }

    /// Copies `archive` into a running agent container's `/work`, for files a task may read (#157). Podman only:
    /// Docker refuses any copy into a container whose root filesystem is read-only.
    pub async fn stage(&self, container: &str, archive: Vec<u8>) -> Result<(), Error> {
        if self.kind()? != EngineKind::Podman {
            return Err(Error::refused(
                "Staged files need Podman: Docker refuses copies into a read-only container",
            ));
        }
        if !CONTAINER.is_match(container) {
            return Err(Error::refused("sandbox: not a container id"));
        }
        let path = format!("/containers/{container}/archive?path=%2Fwork");
        self.api()?.tar("PUT", &path, archive, &[200]).await.map(|_| ())
    }

    /// Joins a running container to `network`.
    pub async fn connect(&self, network: &str, container: &str) -> Result<(), Error> {
        let body = json!({"Container": container});
        let path = format!("/networks/{network}/connect");
        self.api()?
            .call("POST", &path, Some(&body), &[200, 201, 204])
            .await
            .map(|_| ())
    }

    /// Every network the container is attached to, with its address there.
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

    /// Removes `reader`'s volume for `provider`, with any sign-in it holds.
    pub async fn remove_volume(&self, provider: &str, reader: &str) -> Result<(), Error> {
        let name = self.volume_name(provider, reader)?;
        self.api()?
            .call("DELETE", &format!("/volumes/{name}"), None, &[204, 404])
            .await
            .map(|_| ())
    }

    /// The internal network for `provider`'s agents: no route out except through the egress proxy.
    pub async fn internal_network(&self, provider: &str) -> Result<String, Error> {
        self.network(provider, true).await
    }

    /// The network the egress proxy uses to reach the internet. Agents never join it.
    pub async fn egress_network(&self, provider: &str) -> Result<String, Error> {
        self.network(provider, false).await
    }

    async fn network(&self, provider: &str, internal: bool) -> Result<String, Error> {
        check_provider(provider)?;
        let name = format!("{PREFIX}{provider}-{}", if internal { "int" } else { "out" });
        let api = self.api()?;
        let existing = api.call("GET", &format!("/networks/{name}"), None, &[200, 404]).await?;
        if existing.status == 200 {
            // Kotlin reads the flag as text and accepts only `true`/`false`.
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
            "Labels": {LABEL: "network", format!("{LABEL}.provider"): provider}});
        api.call("POST", "/networks/create", Some(&body), &[200, 201]).await?;
        Ok(name)
    }

    /// Starts `run` attached to its standard streams. The process removes the container when it ends.
    pub async fn start(&self, run: &Run) -> Result<ContainerProcess, Error> {
        let id = self.create(run).await?;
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

    /// Runs a container without attaching and returns its exit code. Used for preparation.
    async fn run_to_end(&self, run: &Run, limit: Duration) -> Result<i64, Error> {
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

    /// Creates `run`'s container after the gate, then reads it back; any difference removes it unstarted.
    pub async fn create(&self, run: &Run) -> Result<String, Error> {
        check_provider(&run.provider)?;
        let kind = self.kind()?;
        let spec = sandbox::spec(run, kind);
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
        if let Err(failure) = self.read_back(&id, &spec, kind).await {
            self.discard(&id).await;
            return Err(failure);
        }
        Ok(id)
    }

    async fn read_back(&self, id: &str, spec: &Value, kind: EngineKind) -> Result<(), Error> {
        let api = self.api()?;
        let libpod = if kind == EngineKind::Podman {
            let reply = api.raw("GET", &format!("/v4.0.0/libpod/containers/{id}/json")).await?;
            if reply.status != 200 {
                return Err(Error::refused("engine: Podman did not describe the container"));
            }
            Some(reply.json()?)
        } else {
            None
        };
        let inspect = api.json("GET", &format!("/containers/{id}/json"), None).await?;
        sandbox::verify(&inspect, spec, kind, libpod.as_ref())?;
        Ok(())
    }

    async fn discard(&self, id: &str) {
        if let Ok(api) = self.api() {
            let path = format!("/containers/{id}?force=1&v=1");
            let _ = api.call("DELETE", &path, None, &[200, 204, 404, 409]).await;
        }
    }

    /// How many `role` containers of `provider` the engine holds, running or not.
    pub async fn count(&self, provider: &str, role: Role) -> Result<usize, Error> {
        check_provider(provider)?;
        let name = role.name();
        let filter = encode(&format!(
            "{{\"label\":[\"{LABEL}={name}\",\"{LABEL}.provider={provider}\"]}}"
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
            })
            .count())
    }

    /// Removes containers WordPerch left behind, for example after the server stopped mid-run.
    ///
    /// Call at startup only, and only when no other server could be running agents on this engine: Kotlin's sweep
    /// is never called, and a Kotlin child that runs agents would lose its containers. The front door calls it
    /// through [`crate::host::AgentHost::system_swept`], before its Kotlin child starts and only when that child gets
    /// `intelligence-runs` (S9).
    pub async fn sweep(&self) -> Result<usize, Error> {
        let filter = encode(&format!("{{\"label\":[\"{LABEL}\"]}}"));
        let found = self
            .api()?
            .json("GET", &format!("/containers/json?all=1&filters={filter}"), None)
            .await?;
        let mut removed = 0;
        for container in found.as_array().into_iter().flatten() {
            if !container
                .get("Labels")
                .and_then(Value::as_object)
                .is_some_and(|l| l.contains_key(LABEL))
            {
                continue;
            }
            let Some(id) = container.get("Id").and_then(Value::as_str) else {
                continue;
            };
            self.discard(id).await;
            removed += 1;
        }
        Ok(removed)
    }
}
