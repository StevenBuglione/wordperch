use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{AgentRuntime, labels_of};
use crate::engine::{encode, quote};
use crate::sandbox::LABEL;
use crate::tar::{self, TarEntry};
use crate::{Error, Refused, matches, pattern};

static PINNED: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[a-z0-9][a-z0-9._/-]{0,200}@sha256:[0-9a-f]{64}$"));
static IMAGE_REFERENCE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern("^(?:[a-z0-9][a-z0-9._/-]{0,200}(:[A-Za-z0-9._-]{1,128})?(@sha256:[0-9a-f]{64})?|sha256:[0-9a-f]{64})$")
});
static LABEL_NAME: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[a-z0-9.-]{1,80}$"));
static LABEL_VALUE: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[A-Za-z0-9._-]{1,80}$"));

#[derive(Clone, Copy)]
pub struct ImageBuild<'a> {
    pub tag: &'a str,
    pub files: &'a [TarEntry],
    pub user: &'a str,
    pub entrypoint: &'a [String],
    pub labels: &'a BTreeMap<String, String>,
    pub from: &'a str,
}

impl std::fmt::Debug for ImageBuild<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageBuild")
            .field("tag", &self.tag)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

fn check_reference(reference: &str) -> Result<(), Refused> {
    if matches(&IMAGE_REFERENCE, reference) && !reference.contains("..") {
        Ok(())
    } else {
        Err(Refused::new("sandbox: not an image reference"))
    }
}

fn image_id(id: &str) -> String {
    if id.starts_with("sha256:") {
        id.to_owned()
    } else {
        format!("sha256:{id}")
    }
}

impl AgentRuntime {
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

    pub async fn labels(&self, image: &str) -> Result<BTreeMap<String, String>, Error> {
        check_reference(image)?;
        let found = self.api()?.json("GET", &format!("/images/{image}/json"), None).await?;
        Ok(labels_of(found.get("Config").and_then(|c| c.get("Labels"))))
    }

    pub async fn build_image(&self, build: ImageBuild<'_>) -> Result<String, Error> {
        let ImageBuild {
            tag,
            files,
            user,
            entrypoint,
            labels,
            from,
        } = build;
        let last = tag.rsplit('/').next().unwrap_or(tag);
        if !matches(&IMAGE_REFERENCE, tag) || tag.contains("..") || !last.contains(':') {
            return Err(Error::refused("sandbox: not an image tag"));
        }
        if from != "scratch" {
            if !matches(&PINNED, from) {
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

    pub async fn images(&self, label: &str, value: &str) -> Result<Vec<String>, Error> {
        if !matches(&LABEL_NAME, label) || !matches(&LABEL_VALUE, value) {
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
}
