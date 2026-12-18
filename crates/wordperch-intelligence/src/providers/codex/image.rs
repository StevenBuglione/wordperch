//! Codex's image (Kotlin `CodexImage`, `AgentImages.codexPlan` and `codexQualification`, #170): the unmodified
//! static program from `OpenAI`'s release archive the owner placed at `WORDPERCH_CODEX_ARCHIVE`, the answer schema, a
//! trust store and a user entry; and the check a new image must pass before it goes live.

use std::io::Read as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sha2::Digest as _;
use tokio::io::AsyncReadExt as _;
use wordperch_agents::host::{CODEX_WAITING, Env, Hosting, ProxyFn};
use wordperch_agents::images::{ImageLayout, LayoutFn, ProgramSource, SmokeFn};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_agents::updates::HarnessPlan;

use super::containers::{self, CodexContainers};
use super::{BINARY, LABEL, SCHEMA, VERSION};

/// The most the program may unpack to. The 0.177.4 build is far smaller.
const MAX_BINARY: usize = 512 << 20;

/// The program inside `OpenAI`'s release archive: a gzip'd tar whose one regular file is the static Codex build. The
/// archive has already matched the recipe's SHA-256. Anything else in it, a link or a second file, refuses.
pub fn unpack(archive: &[u8]) -> Result<Vec<u8>, String> {
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(archive)
        .take((MAX_BINARY + (1 << 20)) as u64)
        .read_to_end(&mut tar)
        .map_err(|_| "The Codex archive is not a gzip'd tar".to_owned())?;
    let mut files = tar::read(&tar, MAX_BINARY).map_err(|e| e.0)?;
    let single = files.len() == 1
        && files[0]
            .path
            .rsplit('/')
            .next()
            .is_some_and(|name| name.starts_with("codex"));
    if !single {
        return Err("The Codex archive does not hold exactly one Codex program".to_owned());
    }
    Ok(files.remove(0).bytes)
}

fn entry(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<TarEntry, String> {
    TarEntry::new(path, bytes, mode).map_err(|e| e.0)
}

/// The image's files around `binary`, with the trust store read from `trust_store`.
pub fn layout(trust_store: &std::path::Path, binary: Vec<u8>) -> Result<ImageLayout, String> {
    let digest = crate::providers::hex(&sha2::Sha256::digest(&binary));
    let trust = std::fs::read(trust_store).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for folder in [
        "etc",
        "etc/ssl",
        "etc/ssl/certs",
        "opt",
        "opt/codex",
        "profile",
        "work",
        "tmp",
        "var",
        "var/empty",
    ] {
        files.push(entry(folder, None, if folder == "tmp" { 0x3ff } else { 0x1ed })?);
    }
    files.push(entry(&BINARY[1..], Some(binary), 0x1ed)?);
    files.push(entry(&SCHEMA[1..], Some(containers::schema().into_bytes()), 0x1a4)?);
    files.push(entry("etc/ssl/certs/ca-certificates.crt", Some(trust), 0x1a4)?);
    files.push(entry(
        "etc/passwd",
        Some(b"codex:x:1000:1000::/tmp:/nonexistent\n".to_vec()),
        0x1a4,
    )?);
    files.push(entry("etc/group", Some(b"codex:x:1000:\n".to_vec()), 0x1a4)?);
    let mut layout = ImageLayout::new(files, vec![BINARY.to_owned()]);
    layout.labels.insert(LABEL.to_owned(), digest);
    Ok(layout)
}

/// For the recipe images, from the release archive as the recipe names it.
pub fn archive_layout(trust_store: PathBuf) -> LayoutFn {
    Arc::new(move |archive: &[u8]| layout(&trust_store, unpack(archive)?))
}

fn setting(env: &Env, name: &str) -> Option<String> {
    env(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// Codex's plan (Kotlin `AgentImages.codexPlan`): it waits until the owner places `OpenAI`'s archive on the server;
/// then the program goes into the image unmodified, with the trust store at `WORDPERCH_CODEX_TRUST_STORE` (by
/// default the system's). `None` only if the recipe could not name an image, which a pinned recipe never does.
pub fn plan(runtime: &AgentRuntime, env: &Env, hosting: &Hosting) -> Option<HarnessPlan> {
    let recipe = wordperch_agents::recipes::codex().recipe?.image_recipe().ok()?;
    let Some(archive) = setting(env, "WORDPERCH_CODEX_ARCHIVE") else {
        return Some(HarnessPlan::waiting(recipe, CODEX_WAITING));
    };
    let trust =
        setting(env, "WORDPERCH_CODEX_TRUST_STORE").unwrap_or_else(|| "/etc/ssl/certs/ca-certificates.crt".to_owned());
    Some(HarnessPlan {
        recipe,
        source: ProgramSource::Local(PathBuf::from(archive)),
        layout: archive_layout(PathBuf::from(trust)),
        smoke: qualification(
            runtime.clone(),
            Arc::clone(&hosting.prepare),
            Arc::clone(&hosting.proxy),
        ),
        unmanaged: false,
    })
}

/// Codex's check before a new image goes live (#170): in an empty scratch volume, behind its proxy, the image must
/// report the recipe's version. It needs no account, so it never touches a reader's sign-in.
pub fn qualification(runtime: AgentRuntime, prepare: ImageFn, proxy: ProxyFn) -> SmokeFn {
    Arc::new(move |image: String| {
        let (runtime, prepare, proxy) = (runtime.clone(), Arc::clone(&prepare), Arc::clone(&proxy));
        Box::pin(async move { qualify(runtime, prepare, proxy, &image).await })
    })
}

async fn qualify(runtime: AgentRuntime, prepare: ImageFn, proxy: ProxyFn, image: &str) -> Vec<String> {
    let did_not_start = |message: &str| vec![format!("Codex did not start: {message}")];
    let reader = match wordperch_accounts::uuid() {
        Ok(id) => format!("qualification-{id}"),
        Err(_) => return did_not_start("no random id"),
    };
    let prepare_image = match prepare().await {
        Ok(image) => image,
        Err(failure) => return did_not_start(failure.message()),
    };
    let containers = match CodexContainers::new(runtime.clone(), image, &prepare_image, proxy) {
        Ok(containers) => containers,
        Err(failure) => return did_not_start(&failure.to_string()),
    };
    let checked = version(&runtime, &containers, &reader).await;
    let _ = containers.remove_volume(&reader).await;
    match checked {
        Ok(printed) if printed.contains(VERSION) => Vec::new(),
        Ok(_) => vec!["Codex reported another version".to_owned()],
        Err(message) => did_not_start(&message),
    }
}

async fn version(runtime: &AgentRuntime, containers: &CodexContainers, reader: &str) -> Result<String, String> {
    let volume = containers.fresh_volume(reader).await.map_err(|f| f.to_string())?;
    let run = containers
        .sandbox_run(&volume, &["--version".to_owned()])
        .await
        .map_err(|f| f.to_string())?;
    let process = runtime.start(&run).await.map_err(|e| e.message().to_owned())?;
    process.close_input().await;
    let mut printed = Vec::new();
    if let Some(stdout) = process.stdout() {
        let _ = stdout.take(4096).read_to_end(&mut printed).await;
    }
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    Ok(String::from_utf8_lossy(&printed).into_owned())
}
