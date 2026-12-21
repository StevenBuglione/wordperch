use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::Error;
use crate::runtime::{AgentRuntime, ImageBuild, UNPACK};
use crate::sandbox::{PREPARE_ENTRYPOINT, PROFILE};
use crate::tar::TarEntry;

pub const HELPERS_ENV: &str = "WORDPERCH_AGENT_HELPERS";
pub const PREPARE_LABEL: &str = "dev.wordperch.prepare.sha256";

pub fn folder() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(HELPERS_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.parent()?.join("libexec/wordperch/agent"))
}

pub async fn bundled(runtime: &AgentRuntime, program: &str, what: &str) -> Result<Vec<u8>, Error> {
    let architecture = runtime.ready()?.0.architecture.clone();
    if architecture != "amd64" && architecture != "arm64" {
        return Err(Error::refused(format!(
            "The {what} is not built for {architecture} engines"
        )));
    }
    let path = folder().map(|f| f.join(format!("{program}-linux-{architecture}")));
    match path {
        Some(path) => tokio::fs::read(&path)
            .await
            .map_err(|_| Error::refused(format!("This server was built without the {what}"))),
        None => Err(Error::refused(format!("This server was built without the {what}"))),
    }
}

pub async fn build_prepare_image(runtime: &AgentRuntime, bytes: &[u8]) -> Result<String, Error> {
    let digest = crate::sha256(bytes);
    let files = [
        TarEntry::new("bin", None, 0x1ed)?,
        TarEntry::new("bin/sh", Some(bytes.to_vec()), 0x1ed)?,
        TarEntry::new(UNPACK.trim_start_matches('/'), Some(bytes.to_vec()), 0x1ed)?,
        TarEntry::new(PROFILE.trim_start_matches('/'), None, 0x1ed)?,
    ];
    let tag = format!("localhost/wordperch-prepare:{}", &digest[..16]);
    let labels = BTreeMap::from([(PREPARE_LABEL.to_owned(), digest)]);
    let entrypoint = [PREPARE_ENTRYPOINT[0].to_owned()];
    runtime
        .build_image(ImageBuild {
            tag: &tag,
            files: &files,
            user: "0:0",
            entrypoint: &entrypoint,
            labels: &labels,
            from: "scratch",
        })
        .await
}

pub async fn bundled_prepare_image(runtime: &AgentRuntime) -> Result<String, Error> {
    let bytes = bundled(runtime, "prepare", "volume helper").await?;
    build_prepare_image(runtime, &bytes).await
}
