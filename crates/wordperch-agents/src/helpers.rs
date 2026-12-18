//! The static Go helpers that ship with the server (#268): Nix builds them from `tools/dev/opencode` and the server
//! package links them at `libexec/wordperch/agent/<program>-linux-<arch>`, beside `bin/wordperch`. They are copied
//! into images `FROM scratch`; none ever runs on the host.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::Error;
use crate::runtime::AgentRuntime;
use crate::sandbox::{PREPARE_ENTRYPOINT, PROFILE};
use crate::tar::TarEntry;

/// Overrides where the helpers are, for a development build run outside the Nix package.
pub const HELPERS_ENV: &str = "WORDPERCH_AGENT_HELPERS";
/// The label carrying the volume helper's digest.
pub const PREPARE_LABEL: &str = "dev.wordperch.prepare.sha256";

/// The folder holding the helpers: `WORDPERCH_AGENT_HELPERS`, or `../libexec/wordperch/agent` from the server.
pub fn folder() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(HELPERS_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.parent()?.join("libexec/wordperch/agent"))
}

/// The bytes of `program` built for the engine's architecture. `what` names it in the refusal.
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

/// The image that prepares a reader's new volume (Kotlin `PrepareImage`, #175): only the volume helper at
/// `/bin/sh`, `FROM scratch`. That program is not a shell: it runs the sandbox's one fixed ownership step.
pub async fn build_prepare_image(runtime: &AgentRuntime, bytes: &[u8]) -> Result<String, Error> {
    let digest = crate::sha256(bytes);
    let files = [
        TarEntry::new("bin", None, 0x1ed)?,
        TarEntry::new("bin/sh", Some(bytes.to_vec()), 0x1ed)?,
        TarEntry::new(PROFILE.trim_start_matches('/'), None, 0x1ed)?,
    ];
    let tag = format!("localhost/wordperch-prepare:{}", &digest[..16]);
    let labels = BTreeMap::from([(PREPARE_LABEL.to_owned(), digest)]);
    let entrypoint = [PREPARE_ENTRYPOINT[0].to_owned()];
    runtime
        .build_image(&tag, &files, "0:0", &entrypoint, &labels, "scratch")
        .await
}

/// The volume helper image built from the helper that ships with the server.
pub async fn bundled_prepare_image(runtime: &AgentRuntime) -> Result<String, Error> {
    let bytes = bundled(runtime, "prepare", "volume helper").await?;
    build_prepare_image(runtime, &bytes).await
}
