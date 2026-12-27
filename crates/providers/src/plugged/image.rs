use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use wordperch_agents::helpers::{HELPERS_ENV, folder};
use wordperch_agents::host::{Env, VENDOR_WAITING};
use wordperch_agents::images::ImageLayout;
use wordperch_agents::libraries::Libraries;
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::recipes::book::Recipes;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_agents::updates::{HarnessPlan, Helper};
use wordperch_harness_api::{Supplied, Supply};

use super::sandbox::{BINARY, TERMINAL, TERMINAL_LABEL, run};

const MOST_BYTES: usize = 512 << 20;
const TRUST_STORE: &str = "/etc/ssl/certs/ca-certificates.crt";
const FOLDERS: [&str; 11] = [
    "lib",
    "lib64",
    "etc",
    "etc/ssl",
    "etc/ssl/certs",
    "opt",
    "opt/agent",
    "profile",
    "work",
    "var",
    "var/empty",
];

fn unpacked(download: &[u8], member: Option<&str>) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let Some(member) = member else {
        return Ok(download.to_vec());
    };
    let limit = u64::try_from(MOST_BYTES).unwrap_or(u64::MAX);
    let mut archive = Vec::new();
    flate2::read::GzDecoder::new(download)
        .take(limit)
        .read_to_end(&mut archive)
        .map_err(|_| "The download is not a .tar.gz archive".to_owned())?;
    let files = tar::read(&archive, MOST_BYTES).map_err(|refused| refused.0)?;
    let named = |path: &str| path.rsplit('/').next() == Some(member);
    let mut found = files.into_iter().filter(|file| named(&file.path));
    match (found.next(), found.next()) {
        (Some(program), None) => Ok(program.bytes),
        _ => Err(format!("The download does not hold exactly one {member}")),
    }
}

fn entry(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<TarEntry, String> {
    TarEntry::new(path, bytes, mode).map_err(|refused| refused.0)
}

fn layout(
    libraries: Option<&Libraries>,
    platform: &str,
    trust_store: &Path,
    program: Vec<u8>,
    terminal: Option<&[u8]>,
) -> Result<ImageLayout, String> {
    let trusted = std::fs::read(trust_store).map_err(|why| format!("{}: {why}", trust_store.display()))?;
    let mut files = vec![entry("tmp", None, 0o1777)?];
    for folder in FOLDERS {
        files.push(entry(folder, None, 0o755)?);
    }
    if let Some(libraries) = libraries {
        files.extend(libraries.entries(platform)?);
    }
    let named = b"agent:x:1000:1000::/profile:/nonexistent\n".to_vec();
    files.push(entry(BINARY.trim_start_matches('/'), Some(program), 0o755)?);
    files.push(entry(TRUST_STORE.trim_start_matches('/'), Some(trusted), 0o644)?);
    files.push(entry("etc/passwd", Some(named), 0o644)?);
    files.push(entry("etc/group", Some(b"agent:x:1000:\n".to_vec()), 0o644)?);
    if let Some(helper) = terminal {
        files.push(entry(TERMINAL.trim_start_matches('/'), Some(helper.to_vec()), 0o755)?);
    }
    let mut layout = ImageLayout::new(files, vec![BINARY.to_owned()]);
    if let Some(helper) = terminal {
        let label = (TERMINAL_LABEL.to_owned(), wordperch_agents::sha256(helper));
        layout.labels.extend([label]);
    }
    Ok(layout)
}

fn terminal(env: &Env, supplied: &Supplied, platform: &str) -> Option<Vec<u8>> {
    supplied.voice.as_ref()?.terminal.as_ref()?;
    let folder = env(HELPERS_ENV).map(PathBuf::from).or_else(folder)?;
    let architecture = platform.rsplit('/').next()?;
    let helper = std::fs::read(folder.join(format!("terminal-linux-{architecture}")));
    helper
        .inspect_err(|_| {
            tracing::warn!(
                program = supplied.supply.name,
                "this server was built without the terminal, so the program's voice stays unavailable"
            );
        })
        .ok()
}

fn with_terminal(mut recipe: ImageRecipe, terminal: Option<&[u8]>) -> ImageRecipe {
    if let Some(helper) = terminal {
        let both = format!("{}\n{}", recipe.revision, wordperch_agents::sha256(helper));
        recipe.revision = wordperch_agents::sha256(both.as_bytes()).chars().take(12).collect();
    }
    recipe
}

async fn qualify(runtime: &AgentRuntime, supply: &Supply, id: &str, image: &str) -> Vec<String> {
    let name = &supply.name;
    let process = match runtime.start(&run(supply, image, &supply.version_arguments, id)).await {
        Ok(process) => process,
        Err(failure) => return vec![format!("{name} did not start: {}", failure.message())],
    };
    process.close_input().await;
    drop(process.stderr());
    let printed = match process.stdout() {
        Some(out) => crate::lines::all(out, 4096).await,
        None => Vec::new(),
    };
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    if String::from_utf8_lossy(&printed).contains(&supply.version) {
        Vec::new()
    } else {
        vec![format!("{name} reported another version")]
    }
}

pub fn plan(runtime: &AgentRuntime, env: &Env, recipes: &Recipes, supplied: &Arc<Supplied>) -> Option<HarnessPlan> {
    let platform = runtime.platform().ok()?;
    let (chosen, placed) = recipes.choose(&supplied.id, &platform, None)?;
    let Some(recipe) = chosen.document.harness(&platform) else {
        return HarnessPlan::unavailable(&chosen.document, &platform);
    };
    let helper = terminal(env, supplied, &platform);
    let newest = helper.as_deref().map(|helper| Helper {
        label: TERMINAL_LABEL,
        sha256: wordperch_agents::sha256(helper),
    });
    let Some(program) = placed else {
        let waiting = with_terminal(chosen.image(&recipe)?, helper.as_deref());
        return Some(HarnessPlan::waiting(waiting, VENDOR_WAITING));
    };
    let build = recipes.build(&chosen, recipe, &platform, program, None)?;
    let libraries = build.libraries;
    let trust_store = PathBuf::from(env("WORDPERCH_AGENT_TRUST_STORE").unwrap_or_else(|| TRUST_STORE.to_owned()));
    let member = supplied.supply.archive_member.clone();
    let (engine, held) = (runtime.clone(), Arc::clone(supplied));
    Some(HarnessPlan {
        recipe: with_terminal(build.recipe, helper.as_deref()),
        source: build.source,
        layout: Arc::new(move |download| {
            let program = unpacked(download, member.as_deref())?;
            layout(libraries.as_ref(), &platform, &trust_store, program, helper.as_deref())
        }),
        smoke: Arc::new(move |image| {
            let (runtime, supplied) = (engine.clone(), Arc::clone(&held));
            Box::pin(async move { qualify(&runtime, &supplied.supply, &supplied.id, &image).await })
        }),
        helper: Arc::new(move || newest.clone()),
        unmanaged: false,
    })
}
