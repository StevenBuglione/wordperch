use std::collections::BTreeMap;

use serde_json::Value;

use super::{AgentRuntime, Installation, labels_of};
use crate::engine::encode;
use crate::sandbox::LABEL;
use crate::{Error, Refused};

pub const CLAIMED: &str = "dev.wordperch.agent.claimed";
const CLAIMS: &str = "localhost/wordperch-in-use/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Released {
    Removed,
    Busy,
    UsedElsewhere,
    MaybeUsedElsewhere,
}

pub(crate) fn names_of(image: &Value) -> Vec<String> {
    let names = image.get("RepoTags").and_then(Value::as_array);
    names
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|name| !name.starts_with("<none>"))
        .map(str::to_owned)
        .collect()
}

impl Installation {
    fn claims(&self) -> String {
        format!("{CLAIMS}{}", self.id())
    }

    fn claimed_here(&self, name: &str) -> bool {
        name.strip_prefix(&self.claims())
            .is_some_and(|rest| rest.starts_with(':'))
    }

    pub(crate) fn only_others_claim(&self, names: &[String]) -> bool {
        let mut claims = names.iter().filter(|name| name.starts_with(CLAIMS)).peekable();
        claims.peek().is_some() && !claims.any(|name| self.claimed_here(name))
    }
}

impl AgentRuntime {
    pub async fn claim(&self, image: &str) -> Result<(), Error> {
        let digest = image
            .strip_prefix("sha256:")
            .ok_or_else(|| Refused::new("sandbox: only an image id can be claimed"))?;
        let name = encode(&self.installation.claims());
        let path = format!("/images/{image}/tag?repo={name}&tag={digest}");
        self.api()?.call("POST", &path, None, &[200, 201]).await.map(|_| ())
    }

    pub async fn release(&self, image: &str) -> Result<Released, Error> {
        let Some((labels, names)) = self.described(image).await? else {
            return Ok(Released::Removed);
        };
        if labels.get(LABEL).map(String::as_str) != Some("image") {
            return Err(Error::refused(format!("sandbox: WordPerch did not build {image}")));
        }
        for name in names.iter().filter(|name| self.installation.claimed_here(name)) {
            if !self.drop_name(name).await? {
                return Ok(Released::Busy);
            }
        }
        let Some((_, names)) = self.described(image).await? else {
            return Ok(Released::Removed);
        };
        if names.iter().any(|name| name.starts_with(CLAIMS)) {
            return Ok(Released::UsedElsewhere);
        }
        if !labels.contains_key(CLAIMED) {
            return Ok(Released::MaybeUsedElsewhere);
        }
        let nameless = names.is_empty().then(|| image.to_owned());
        for name in names.into_iter().chain(nameless) {
            if !self.drop_name(&name).await? {
                return Ok(Released::Busy);
            }
        }
        Ok(Released::Removed)
    }

    async fn described(&self, image: &str) -> Result<Option<(BTreeMap<String, String>, Vec<String>)>, Error> {
        super::images::check_reference(image)?;
        let path = format!("/images/{image}/json");
        let reply = self.api()?.call("GET", &path, None, &[200, 404]).await?;
        if reply.status == 404 {
            return Ok(None);
        }
        let found = reply.json()?;
        let labels = labels_of(found.get("Config").and_then(|config| config.get("Labels")));
        Ok(Some((labels, names_of(&found))))
    }

    async fn drop_name(&self, name: &str) -> Result<bool, Error> {
        super::images::check_reference(name)?;
        let path = format!("/images/{name}");
        let reply = self.api()?.call("DELETE", &path, None, &[200, 404, 409]).await?;
        Ok(reply.status != 409)
    }
}
