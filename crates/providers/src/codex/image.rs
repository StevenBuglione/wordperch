use std::io::Read as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sha2::Digest as _;
use tokio::io::AsyncReadExt as _;
use wordperch_agents::host::{Env, Hosting, ProxyFn, waiting};
use wordperch_agents::images::{ImageLayout, LayoutFn, SmokeFn};
use wordperch_agents::libraries::Companions;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_agents::updates::{HarnessPlan, no_helper};

use super::containers::CodexContainers;
use super::{BINARY, LABEL};

const MAX_BINARY: usize = 512 << 20;

pub fn unpack(archive: &[u8]) -> Result<Vec<u8>, String> {
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(archive)
        .take(u64::try_from(MAX_BINARY + (1 << 20)).unwrap_or(u64::MAX))
        .read_to_end(&mut tar)
        .map_err(|_| "The ChatGPT archive is not a gzip'd tar".to_owned())?;
    let files = tar::read(&tar, MAX_BINARY).map_err(|e| e.0)?;
    let mut files = files.into_iter();
    match (files.next(), files.next()) {
        (Some(only), None)
            if only
                .path
                .rsplit('/')
                .next()
                .is_some_and(|name| name.starts_with("codex")) =>
        {
            Ok(only.bytes)
        }
        _ => Err("The ChatGPT archive does not hold exactly one program".to_owned()),
    }
}

fn entry(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<TarEntry, String> {
    TarEntry::new(path, bytes, mode).map_err(|e| e.0)
}

pub fn layout(
    trust_store: &std::path::Path,
    binary: Vec<u8>,
    companions: Vec<(String, Vec<u8>)>,
) -> Result<ImageLayout, String> {
    let digest = crate::hex(&sha2::Sha256::digest(&binary));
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
    for (name, program) in companions {
        files.push(entry(&format!("opt/codex/{name}"), Some(program), 0x1ed)?);
    }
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

pub fn archive_layout(trust_store: PathBuf, companions: Option<Companions>) -> LayoutFn {
    Arc::new(move |archive: &[u8]| {
        let supplied = companions
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), Companions::archives)?;
        let unpacked = supplied
            .into_iter()
            .map(|(name, archive)| Ok((name, unpack(&archive)?)))
            .collect::<Result<_, String>>()?;
        layout(&trust_store, unpack(archive)?, unpacked)
    })
}

fn setting(env: &Env, name: &str) -> Option<String> {
    env(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

pub fn plan(runtime: &AgentRuntime, env: &Env, hosting: &Hosting) -> Option<HarnessPlan> {
    let platform = runtime.platform().ok()?;
    let recipes = &hosting.recipes;
    let archive = setting(env, "WORDPERCH_CODEX_ARCHIVE").map(PathBuf::from);
    let (chosen, placed) = recipes.choose("codex", &platform, archive.as_deref())?;
    let version = chosen.document.version.clone();
    let Some(recipe) = chosen.document.harness(&platform) else {
        return HarnessPlan::unavailable(&chosen.document, &platform);
    };
    let Some(program) = placed else {
        return Some(HarnessPlan::waiting(
            chosen.image(&recipe)?,
            &waiting("codex", &version),
        ));
    };
    let build = recipes.build(&chosen, recipe, &platform, program, None)?;
    let trust =
        setting(env, "WORDPERCH_CODEX_TRUST_STORE").unwrap_or_else(|| "/etc/ssl/certs/ca-certificates.crt".to_owned());
    Some(HarnessPlan {
        recipe: build.recipe,
        source: build.source,
        layout: archive_layout(PathBuf::from(trust), build.companions),
        smoke: qualification(
            runtime.clone(),
            version,
            Arc::clone(&hosting.prepare),
            Arc::clone(&hosting.proxy),
        ),
        helper: no_helper(),
        unmanaged: false,
    })
}

pub fn qualification(runtime: AgentRuntime, version: String, prepare: ImageFn, proxy: ProxyFn) -> SmokeFn {
    Arc::new(move |image: String| {
        let (runtime, version) = (runtime.clone(), version.clone());
        let (prepare, proxy) = (Arc::clone(&prepare), Arc::clone(&proxy));
        Box::pin(async move { qualify(runtime, &version, prepare, proxy, &image).await })
    })
}

async fn qualify(runtime: AgentRuntime, expected: &str, prepare: ImageFn, proxy: ProxyFn, image: &str) -> Vec<String> {
    let did_not_start = |message: &str| vec![format!("ChatGPT did not start: {message}")];
    let reader = match wordperch_store::uuid() {
        Ok(id) => format!("qualification-{id}"),
        Err(_) => return did_not_start("no random id"),
    };
    let prepare_image = match prepare().await {
        Ok(image) => image,
        Err(failure) => return did_not_start(failure.message()),
    };
    let containers = match CodexContainers::new(runtime, image, &prepare_image, proxy) {
        Ok(containers) => containers,
        Err(failure) => return did_not_start(&failure.to_string()),
    };
    let checked = printed(&containers, &reader, &["--version"], 4096).await;
    drop(containers.remove_volume(&reader).await);
    match checked {
        Ok(printed) if printed.contains(expected) => Vec::new(),
        Ok(_) => vec!["ChatGPT reported another version".to_owned()],
        Err(message) => did_not_start(&message),
    }
}

pub(super) async fn printed(
    containers: &CodexContainers,
    reader: &str,
    arguments: &[&str],
    most: usize,
) -> Result<String, String> {
    let arguments: Vec<String> = arguments.iter().map(|argument| (*argument).to_owned()).collect();
    let volume = containers.fresh_volume(reader).await.map_err(|f| f.to_string())?;
    let run = containers
        .sandbox_run(&volume, &arguments)
        .await
        .map_err(|f| f.to_string())?;
    let process = containers
        .runtime()
        .start(&run)
        .await
        .map_err(|e| e.message().to_owned())?;
    process.close_input().await;
    let mut printed = Vec::new();
    if let Some(stdout) = process.stdout() {
        let most = u64::try_from(most).unwrap_or(u64::MAX);
        drop(stdout.take(most).read_to_end(&mut printed).await);
    }
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    Ok(String::from_utf8_lossy(&printed).into_owned())
}
