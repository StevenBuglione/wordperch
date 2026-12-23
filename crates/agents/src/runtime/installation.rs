use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{AgentRuntime, labels_of};
use crate::engine::encode;
use crate::sandbox::{LABEL, OWNER};
use crate::{Error, Refused, matches, pattern};

pub const INSTALLATION: &str = "agent-installation.id";

static ID: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[a-z0-9]{1,32}$"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation(String);

impl Installation {
    pub fn open(state: &Path) -> Result<Self, Error> {
        let file = state.join(INSTALLATION);
        if std::fs::symlink_metadata(&file).is_err() {
            let mut id = [0u8; 8];
            getrandom::fill(&mut id).map_err(|_| Error::refused("No random numbers"))?;
            crate::files::create(&file, crate::hex(&id).as_bytes())?;
        }
        let damaged = || Error::refused(format!("{INSTALLATION} in the state folder is damaged"));
        let meta = std::fs::symlink_metadata(&file).map_err(|_| damaged())?;
        if !meta.is_file() {
            return Err(damaged());
        }
        let id = std::fs::read_to_string(&file).map_err(|_| damaged())?;
        Self::named(id.trim()).map_err(|_| damaged())
    }

    pub fn named(id: &str) -> Result<Self, Refused> {
        if matches(&ID, id) {
            Ok(Self(id.to_owned()))
        } else {
            Err(Refused::new("an installation id is lowercase letters and digits"))
        }
    }

    pub fn id(&self) -> &str {
        &self.0
    }

    pub(super) fn owns(&self, labels: &BTreeMap<String, String>) -> Option<bool> {
        labels.get(OWNER).map(|owner| *owner == self.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Earlier {
    pub removed: usize,
    pub left: Vec<String>,
}

impl AgentRuntime {
    async fn labelled_containers(&self) -> Result<Vec<(String, BTreeMap<String, String>)>, Error> {
        let filter = encode(&format!("{{\"label\":[\"{LABEL}\"]}}"));
        let found = self
            .api()?
            .json("GET", &format!("/containers/json?all=1&filters={filter}"), None)
            .await?;
        Ok(found
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|container| {
                let id = container.get("Id").and_then(Value::as_str)?.to_owned();
                Some((id, labels_of(container.get("Labels"))))
            })
            .filter(|(_, labels)| labels.contains_key(LABEL))
            .collect())
    }

    pub async fn sweep(&self) -> Result<usize, Error> {
        let mut removed = 0;
        for (id, labels) in self.labelled_containers().await? {
            if self.installation.owns(&labels) == Some(true) {
                self.discard(&id).await;
                removed += 1;
            }
        }
        Ok(removed)
    }

    pub async fn sweep_earlier(&self, readers: &[String]) -> Result<Earlier, Error> {
        let mut earlier = Earlier::default();
        for (id, labels) in self.labelled_containers().await? {
            if self.installation.owns(&labels).is_some() {
                continue;
            }
            let provider = labels.get(&format!("{LABEL}.provider")).map_or("", String::as_str);
            if self.mounts_own_volume(&id, provider, readers).await? {
                self.discard(&id).await;
                earlier.removed += 1;
            } else {
                earlier.left.push(crate::take(&id, 12));
            }
        }
        Ok(earlier)
    }

    async fn mounts_own_volume(&self, container: &str, provider: &str, readers: &[String]) -> Result<bool, Error> {
        let path = format!("/containers/{container}/json");
        let reply = self.api()?.call("GET", &path, None, &[200, 404]).await?;
        if reply.status == 404 {
            return Ok(false);
        }
        let own = self.names_of(provider, readers);
        let inspect = reply.json()?;
        let mounts = inspect.get("Mounts").and_then(Value::as_array);
        Ok(mounts
            .into_iter()
            .flatten()
            .filter_map(|mount| mount.get("Name")?.as_str())
            .any(|name| own.contains(name)))
    }
}
