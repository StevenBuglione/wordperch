use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use wordperch_agents::host::{Env, lazy_image, waiting};
use wordperch_agents::images::ImageLayout;
use wordperch_agents::libraries::Libraries;
use wordperch_agents::recipes::book::Recipes;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{AGENT_USER, Role, Run};
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_agents::updates::{HarnessPlan, no_helper};

use super::{BINARY, LABEL, MAX_BINARY, PROVIDER, relay};

pub fn unpack(archive: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let mut tar = Vec::new();
    let limit = u64::try_from(MAX_BINARY + (1 << 20)).unwrap_or(u64::MAX);
    flate2::read::GzDecoder::new(archive)
        .take(limit)
        .read_to_end(&mut tar)
        .map_err(|_| "The OpenRouter program's archive is not a gzip'd tar".to_owned())?;
    let files = tar::read(&tar, MAX_BINARY).map_err(|r| r.0)?;
    match files.as_slice() {
        [program] if program.path == "opencode" => Ok(program.bytes.clone()),
        _ => Err("The OpenRouter program's archive does not hold exactly one program".to_owned()),
    }
}

fn entry(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<TarEntry, String> {
    TarEntry::new(path, bytes, mode).map_err(|r| r.0)
}

fn file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn layout(
    libraries: &Libraries,
    platform: &str,
    trust_store: &Path,
    binary: Vec<u8>,
) -> Result<ImageLayout, String> {
    let digest = wordperch_agents::sha256(&binary);
    let folders = [
        "lib",
        "lib64",
        "etc",
        "etc/ssl",
        "etc/ssl/certs",
        "opt",
        "opt/opencode",
        "profile",
        "work",
        "tmp",
        "var",
        "var/empty",
    ];
    let mut files = Vec::new();
    for folder in folders {
        files.push(entry(folder, None, if folder == "tmp" { 0x3ff } else { 0x1ed })?);
    }
    files.extend(libraries.entries(platform)?);
    files.push(entry(BINARY.trim_start_matches('/'), Some(binary), 0x1ed)?);
    files.push(entry(
        "etc/ssl/certs/ca-certificates.crt",
        Some(file(trust_store)?),
        0x1a4,
    )?);
    files.push(entry(
        "etc/passwd",
        Some(b"opencode:x:1000:1000::/tmp:/nonexistent\n".to_vec()),
        0x1a4,
    )?);
    files.push(entry("etc/group", Some(b"opencode:x:1000:\n".to_vec()), 0x1a4)?);
    let mut layout = ImageLayout::new(files, vec![BINARY.to_owned()]);
    layout.labels.insert(LABEL.to_owned(), digest);
    Ok(layout)
}

pub fn version_run(image: &str) -> Run {
    let mut run = Run::new(Role::Agent, image, &["--version"], PROVIDER);
    run.entrypoint = Some(vec![BINARY.to_owned()]);
    run.environment = [
        ("HOME", "/tmp"),
        ("PATH", "/opt/opencode"),
        ("LD_LIBRARY_PATH", "/lib"),
        ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    run.memory_mib = 512;
    run.processes = 64;
    run
}

pub async fn qualify(runtime: &AgentRuntime, expected: &str, image: &str) -> Vec<String> {
    let process = match runtime.start(&version_run(image)).await {
        Ok(process) => process,
        Err(failure) => return vec![format!("OpenRouter's program did not start: {}", failure.message())],
    };
    process.close_input().await;
    drop(process.stderr());
    let version = match process.stdout() {
        Some(out) => crate::lines::all(out, 4096).await,
        None => Vec::new(),
    };
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    if String::from_utf8_lossy(&version).contains(expected) {
        Vec::new()
    } else {
        vec!["OpenRouter's program reported another version".to_owned()]
    }
}

pub fn plan(runtime: &AgentRuntime, env: &Env, recipes: &Recipes) -> Option<HarnessPlan> {
    let platform = runtime.platform().ok()?;
    let setting = |name: &str| env(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let archive = setting("WORDPERCH_OPENCODE_ARCHIVE").map(PathBuf::from);
    let (chosen, placed) = recipes.choose("opencode", &platform, archive.as_deref())?;
    let version = chosen.document.version.clone();
    let Some(recipe) = chosen.document.harness(&platform) else {
        return HarnessPlan::unavailable(&chosen.document, &platform);
    };
    let image = chosen.image(&recipe)?;
    let Some(program) = placed else {
        return Some(HarnessPlan::waiting(image, &waiting("opencode", &version)));
    };
    let glibc = setting("WORDPERCH_OPENCODE_GLIBC").or_else(|| setting("WORDPERCH_CLAUDE_GLIBC"));
    let build = recipes.build(&chosen, recipe, &platform, program, glibc.map(PathBuf::from))?;
    let Some(libraries) = build.libraries else {
        return Some(HarnessPlan::waiting(
            image,
            "Set WORDPERCH_OPENCODE_GLIBC to the C library its program links",
        ));
    };
    let trust =
        setting("WORDPERCH_OPENCODE_TRUST_STORE").unwrap_or_else(|| "/etc/ssl/certs/ca-certificates.crt".into());
    let trust = PathBuf::from(trust);
    let checker = runtime.clone();
    Some(HarnessPlan {
        recipe: build.recipe,
        source: build.source,
        layout: Arc::new(move |archive| layout(&libraries, &platform, &trust, unpack(archive)?)),
        smoke: Arc::new(move |image| {
            let (runtime, version) = (checker.clone(), version.clone());
            Box::pin(async move { qualify(&runtime, &version, &image).await })
        }),
        helper: no_helper(),
        unmanaged: false,
    })
}

pub async fn build_relay_image(
    runtime: &AgentRuntime,
    bytes: Vec<u8>,
    trust_store: &Path,
) -> Result<String, wordperch_agents::Error> {
    let digest = wordperch_agents::sha256(&bytes);
    let trust = tokio::fs::read(trust_store)
        .await
        .map_err(|e| wordperch_agents::Error::refused(format!("The trust store can't be read: {e}")))?;
    let files = [
        TarEntry::new("etc", None, 0x1ed)?,
        TarEntry::new("etc/ssl", None, 0x1ed)?,
        TarEntry::new("etc/ssl/certs", None, 0x1ed)?,
        TarEntry::new("relay", Some(bytes), 0x1ed)?,
        TarEntry::new("etc/ssl/certs/ca-certificates.crt", Some(trust), 0x1a4)?,
    ];
    let tag = format!("localhost/wordperch-relay:{}", &digest[..16]);
    let labels = BTreeMap::from([(relay::LABEL.to_owned(), digest)]);
    runtime
        .build_image(wordperch_agents::runtime::ImageBuild {
            tag: &tag,
            files: &files,
            user: AGENT_USER,
            entrypoint: &[relay::BINARY.to_owned()],
            labels: &labels,
            from: "scratch",
        })
        .await
}

pub fn bundled_relay(runtime: Option<AgentRuntime>, trust_store: PathBuf) -> ImageFn {
    let Some(runtime) = runtime else {
        return Arc::new(|| {
            Box::pin(async { Err(wordperch_agents::Error::refused(wordperch_agents::host::NO_ENGINE)) })
        });
    };
    lazy_image(move || {
        let (runtime, trust) = (runtime.clone(), trust_store.clone());
        async move {
            let bytes = wordperch_agents::helpers::bundled(&runtime, "relay", "key relay").await?;
            build_relay_image(&runtime, bytes, &trust).await
        }
    })
}
