use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use hmac::{KeyInit as _, Mac as _};
use serde_json::json;

use super::{AgentRuntime, check_provider, labels_of};
use crate::engine::encode;
use crate::sandbox::{LABEL, OWNER, PREFIX, PROFILE, Role, Run};
use crate::tar::{self, TarEntry};
use crate::{Error, Refused};

pub const VOLUME_KEY: &str = "agent-volume.key";
pub const UNPACK: &str = "/bin/tar";
const UNPACK_ARGUMENTS: [&str; 5] = ["-x", "-f", "-", "-C", PROFILE];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Volumes {
    pub own: Vec<String>,
    pub unclear: Vec<String>,
}

pub fn volume_key(state: &Path) -> Result<Vec<u8>, Error> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let file = state.join(VOLUME_KEY);
    if std::fs::symlink_metadata(&file).is_err() {
        drop(std::fs::create_dir_all(state));
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|_| Error::refused("No random numbers"))?;
        let created = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file);
        if let Ok(mut created) = created {
            use std::io::Write as _;
            drop(created.write_all(&key));
        }
    }
    let damaged = || Error::refused("The agent volume key in the state folder is damaged");
    let meta = std::fs::symlink_metadata(&file).map_err(|_| damaged())?;
    if meta.file_type().is_symlink() || meta.len() != 32 {
        return Err(damaged());
    }
    std::fs::read(&file).map_err(|_| damaged())
}

pub fn volume_name(key: &[u8], provider: &str, reader: &str) -> Result<String, Refused> {
    check_provider(provider)?;
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(key)
        .map_err(|_| Refused::new("the volume key needs at least 16 bytes"))?;
    mac.update(format!("{provider}\0{reader}").as_bytes());
    let digest = mac.finalize().into_bytes();
    Ok(format!(
        "{PREFIX}{provider}-{}",
        crate::hex(digest.get(..16).unwrap_or_default())
    ))
}

impl AgentRuntime {
    pub fn volume_name(&self, provider: &str, reader: &str) -> Result<String, Refused> {
        volume_name(&self.key, provider, reader)
    }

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
        let body = json!({"Name": name, "Labels": {LABEL: "volume", format!("{LABEL}.provider"): provider,
            OWNER: self.installation.id()}});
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
            drop(self.remove_volume(provider, reader).await);
        }
        prepared
    }

    pub(super) fn names_of(&self, provider: &str, readers: &[String]) -> BTreeSet<String> {
        readers
            .iter()
            .filter_map(|reader| self.volume_name(provider, reader).ok())
            .collect()
    }

    async fn volumes(&self, filter: &str) -> Result<Vec<(String, BTreeMap<String, String>)>, Error> {
        let found = self
            .api()?
            .json("GET", &format!("/volumes?filters={}", encode(filter)), None)
            .await?;
        Ok(found
            .get("Volumes")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|volume| {
                Some((
                    volume.get("Name")?.as_str()?.to_owned(),
                    labels_of(volume.get("Labels")),
                ))
            })
            .collect())
    }

    pub async fn volumes_of(&self, provider: &str, readers: &[String]) -> Result<Volumes, Error> {
        check_provider(provider)?;
        let filter = format!("{{\"label\":[\"{LABEL}=volume\",\"{LABEL}.provider={provider}\"]}}");
        let (named, prefix) = (self.names_of(provider, readers), format!("{PREFIX}{provider}-"));
        let mut volumes = Volumes::default();
        for (name, labels) in self.volumes(&filter).await? {
            if !name.starts_with(&prefix) {
                continue;
            }
            match self.installation.owns(&labels) {
                Some(true) => volumes.own.push(name),
                None if named.contains(&name) => volumes.own.push(name),
                None => volumes.unclear.push(name),
                Some(false) => {}
            }
        }
        Ok(volumes)
    }

    pub async fn has_volumes_of(&self, provider: &str, readers: &[String]) -> Result<bool, Error> {
        Ok(!self.volumes_of(provider, readers).await?.own.is_empty())
    }

    pub async fn remove_volumes_of(&self, provider: &str, readers: &[String]) -> Result<Volumes, Error> {
        let volumes = self.volumes_of(provider, readers).await?;
        for name in &volumes.own {
            self.api()?
                .call("DELETE", &format!("/volumes/{name}"), None, &[204, 404])
                .await?;
        }
        Ok(volumes)
    }

    pub async fn has_volumes(&self) -> Result<bool, Error> {
        let volumes = self.volumes(&format!("{{\"label\":[\"{LABEL}=volume\"]}}")).await?;
        Ok(volumes
            .iter()
            .any(|(_, labels)| self.installation.owns(labels) != Some(false)))
    }

    pub async fn has_volume(&self, provider: &str, reader: &str) -> Result<bool, Error> {
        let name = self.volume_name(provider, reader)?;
        let reply = self
            .api()?
            .call("GET", &format!("/volumes/{name}"), None, &[200, 404])
            .await?;
        Ok(reply.status == 200)
    }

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
            drop(self.remove_volume(provider, reader).await);
        }
        filled.map(|()| name)
    }

    pub async fn place_files(
        &self,
        provider: &str,
        reader: &str,
        image: &str,
        files: &[(String, Vec<u8>)],
    ) -> Result<(), Error> {
        let volume = self.volume_name(provider, reader)?;
        let folders: std::collections::BTreeSet<&str> = files
            .iter()
            .flat_map(|(path, _)| path.match_indices('/').filter_map(|(end, _)| path.get(..end)))
            .collect();
        let folders = folders.into_iter().map(|path| TarEntry::new(path, None, 0o700));
        let written = files
            .iter()
            .map(|(path, bytes)| TarEntry::new(path, Some(bytes.clone()), 0o600));
        let entries: Vec<TarEntry> = folders.chain(written).collect::<Result<_, _>>()?;
        self.fill(provider, image, &volume, &tar::write(&entries)).await
    }

    async fn fill(&self, provider: &str, image: &str, volume: &str, archive: &[u8]) -> Result<(), Error> {
        use tokio::io::AsyncReadExt as _;
        let mut run = Run::new(Role::Agent, image, &UNPACK_ARGUMENTS, provider);
        run.entrypoint = Some(vec![UNPACK.to_owned()]);
        run.volume = Some(volume.to_owned());
        run.memory_mib = 128;
        run.processes = 16;
        let process = self.start(&run).await?;
        let mut stderr = process.stderr();
        drop(process.write(archive).await);
        process.close_input().await;
        let mut failure = Vec::new();
        if let Some(stderr) = stderr.as_mut() {
            drop(stderr.take(4096).read_to_end(&mut failure).await);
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

    pub async fn remove_volume(&self, provider: &str, reader: &str) -> Result<(), Error> {
        let name = self.volume_name(provider, reader)?;
        self.api()?
            .call("DELETE", &format!("/volumes/{name}"), None, &[204, 404])
            .await
            .map(|_| ())
    }
}
