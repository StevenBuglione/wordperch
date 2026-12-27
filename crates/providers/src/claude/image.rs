use std::collections::BTreeMap;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sha2::Digest as _;
use tokio::io::AsyncReadExt as _;
use wordperch_agents::cache::Placed;
use wordperch_agents::host::{Env, Hosting, ProxyFn, VENDOR_WAITING};
use wordperch_agents::images::{ImageLayout, LayoutFn, SmokeFn};
use wordperch_agents::libraries::Libraries;
use wordperch_agents::recipes::book::Recipes;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::TarEntry;
use wordperch_agents::updates::{HarnessPlan, Helper};
use wordperch_harness_api::{AccountState, Harnesses, Loaded};

use super::containers::{ClaudeContainers, Program, Step};
use super::{BINARY, LABEL, LAUNCH, LAUNCH_LABEL, PROVIDER, Times};

pub fn anthropic_builds(recipes: &Recipes, platform: &str) -> BTreeMap<String, String> {
    recipes
        .known("claude")
        .iter()
        .filter_map(|known| {
            let recipe = &known.document;
            Some((recipe.version.clone(), recipe.downloads.get(platform)?.sha256.clone()))
        })
        .collect()
}

const LOADERS: [&str; 2] = ["/lib64/ld-linux-x86-64.so.2", "/lib/ld-linux-aarch64.so.1"];
const NO_LIBRARIES: &str = "Set WORDPERCH_CLAUDE_GLIBC to the folder holding the C library Claude needs";
const TRUST_STORE: &str = "/etc/ssl/certs/ca-certificates.crt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryRefusal {
    Missing,
    NotAFile,
    SharedWrite,
    Wrapper,
    Patched,
    Unknown,
}

impl BinaryRefusal {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Missing => "No Claude installation was found there.",
            Self::NotAFile => "That location is not a program file.",
            Self::SharedWrite => "Other accounts on this computer can change that file.",
            Self::Wrapper => {
                "That is a launcher script that wraps Claude, not Anthropic's Claude program. Package managers such \
                 as Nix do this."
            }
            Self::Patched => {
                "That Claude program was changed after Anthropic published it. Its loader was rewritten, as Nix \
                 packages do."
            }
            Self::Unknown => {
                "That build doesn't match any Claude version Anthropic published that WordPerch has checked."
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ClaudeInstall {
    pub binary: PathBuf,
    pub version: String,
    pub sha256: String,
}

impl std::fmt::Debug for ClaudeInstall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ClaudeInstall({})", self.version)
    }
}

pub fn verify(candidate: &Path, published: &BTreeMap<String, String>) -> Result<ClaudeInstall, BinaryRefusal> {
    verify_with(candidate, published, &digest)
}

fn digest(file: &Path) -> std::io::Result<String> {
    let mut digest = sha2::Sha256::new();
    let mut file = std::fs::File::open(file)?;
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(buffer.get(..count).unwrap_or_default());
    }
    Ok(crate::hex(&digest.finalize()))
}

fn verify_with(
    candidate: &Path,
    published: &BTreeMap<String, String>,
    digest: &dyn Fn(&Path) -> std::io::Result<String>,
) -> Result<ClaudeInstall, BinaryRefusal> {
    let real = std::fs::canonicalize(candidate).map_err(|_| BinaryRefusal::Missing)?;
    let meta = std::fs::symlink_metadata(&real).map_err(|_| BinaryRefusal::Missing)?;
    let mode = meta.permissions().mode();
    if !meta.is_file() || mode & 0o111 == 0 {
        return Err(BinaryRefusal::NotAFile);
    }
    if mode & 0o022 != 0 {
        return Err(BinaryRefusal::SharedWrite);
    }
    let hex = digest(&real).map_err(|_| BinaryRefusal::NotAFile)?;
    let matching: Vec<&String> = published.iter().filter(|(_, v)| **v == hex).map(|(k, _)| k).collect();
    if let [version] = matching.as_slice() {
        return Ok(ClaudeInstall {
            binary: real,
            version: (*version).clone(),
            sha256: hex,
        });
    }
    let mut head = [0u8; 2];
    let got = std::fs::File::open(&real)
        .and_then(|mut f| f.read(&mut head))
        .unwrap_or(0);
    Err(if got == 2 && head == *b"#!" {
        BinaryRefusal::Wrapper
    } else if interpreter(&real).is_some_and(|i| !LOADERS.contains(&i.as_str())) {
        BinaryRefusal::Patched
    } else {
        BinaryRefusal::Unknown
    })
}

pub fn interpreter(file: &Path) -> Option<String> {
    let mut f = std::fs::File::open(file).ok()?;
    let mut ident = [0u8; 6];
    f.read_exact(&mut ident).ok()?;
    if ident != [0x7f, b'E', b'L', b'F', 2, 1] {
        return None;
    }
    let mut read = |at: u64, n: usize| -> Option<Vec<u8>> {
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut bytes = vec![0u8; n];
        f.read_exact(&mut bytes).ok()?;
        Some(bytes)
    };
    let long = |b: Vec<u8>| u64::from_le_bytes(b.try_into().unwrap_or([0; 8]));
    let short = |b: Vec<u8>| u64::from(u16::from_le_bytes(b.try_into().unwrap_or([0; 2])));
    let table = long(read(0x20, 8)?);
    let size = short(read(0x36, 2)?);
    let count = short(read(0x38, 2)?).min(64);
    for i in 0..count {
        let entry = table + i * size;
        if u32::from_le_bytes(read(entry, 4)?.try_into().ok()?) != 3 {
            continue;
        }
        let offset = long(read(entry + 8, 8)?);
        let length = usize::try_from(long(read(entry + 0x20, 8)?).min(4096)).ok()?;
        let bytes = read(offset, length)?;
        return Some(String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_owned());
    }
    None
}

fn entry(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<TarEntry, String> {
    TarEntry::new(path, bytes, mode).map_err(|e| e.0)
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn runtime_files(libraries: &Libraries, platform: &str, trust_store: &Path) -> Result<Vec<TarEntry>, String> {
    let folders = [
        "lib",
        "lib64",
        "etc",
        "etc/ssl",
        "etc/ssl/certs",
        "opt",
        "opt/claude",
        "bin",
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
    files.push(entry(
        "etc/ssl/certs/ca-certificates.crt",
        Some(read(trust_store)?),
        0x1a4,
    )?);
    files.push(entry(
        "etc/passwd",
        Some(b"claude:x:1000:1000::/tmp:/nonexistent\n".to_vec()),
        0x1a4,
    )?);
    files.push(entry("etc/group", Some(b"claude:x:1000:\n".to_vec()), 0x1a4)?);
    Ok(files)
}

pub type LauncherFn = Arc<dyn Fn() -> Result<Vec<u8>, String> + Send + Sync>;

pub fn layout(libraries: Libraries, platform: String, trust_store: PathBuf, launcher: LauncherFn) -> LayoutFn {
    Arc::new(move |binary: &[u8]| {
        let mut files = runtime_files(&libraries, &platform, &trust_store)?;
        files.push(entry(&BINARY[1..], Some(binary.to_vec()), 0x1ed)?);
        let launcher = launcher()?;
        let launcher_sha = wordperch_agents::sha256(&launcher);
        files.push(entry(&LAUNCH[1..], Some(launcher), 0x1ed)?);
        let mut layout = ImageLayout::new(files, vec![BINARY.to_owned()]);
        layout.labels.insert(LABEL.to_owned(), wordperch_agents::sha256(binary));
        layout.labels.insert(LAUNCH_LABEL.to_owned(), launcher_sha);
        Ok(layout)
    })
}

pub fn bundled_launcher(runtime: AgentRuntime) -> LauncherFn {
    Arc::new(move || {
        let architecture = runtime
            .ready()
            .map_err(|e| e.message().to_owned())?
            .0
            .architecture
            .clone();
        if architecture != "amd64" && architecture != "arm64" {
            return Err(format!("Claude's launcher is not built for {architecture} engines"));
        }
        wordperch_agents::helpers::folder()
            .and_then(|f| std::fs::read(f.join(format!("claudelaunch-linux-{architecture}"))).ok())
            .ok_or_else(|| "This server was built without Claude's launcher".to_owned())
    })
}

fn setting(env: &Env, name: &str) -> Option<String> {
    env(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

pub fn plan(
    runtime: &AgentRuntime,
    env: &Env,
    hosting: &Hosting,
    harnesses: Arc<dyn Harnesses>,
) -> Option<HarnessPlan> {
    plan_with(
        runtime,
        env,
        hosting,
        &anthropic_builds(&hosting.recipes, &runtime.platform().ok()?),
        bundled_launcher(runtime.clone()),
        harnesses,
    )
}

pub fn plan_with(
    runtime: &AgentRuntime,
    env: &Env,
    hosting: &Hosting,
    published: &BTreeMap<String, String>,
    launcher: LauncherFn,
    harnesses: Arc<dyn Harnesses>,
) -> Option<HarnessPlan> {
    let platform = runtime.platform().ok()?;
    let recipes = &hosting.recipes;
    let newest = recipes.chosen("claude", &platform)?;
    let Some(declared) = newest.document.harness(&platform) else {
        return HarnessPlan::unavailable(&newest.document, &platform);
    };
    let waiting = |reason: &str| Some(HarnessPlan::waiting(declared.image_recipe().ok()?, reason));
    let own = setting(env, "WORDPERCH_CLAUDE_PROGRAM")
        .map(|chosen| verify_with(Path::new(&chosen), published, &|file| recipes.digest(file)));
    let file = own.as_ref().and_then(|own| own.as_ref().ok());
    let (source, placed) = recipes.choose("claude", &platform, file.map(|file| file.binary.as_path()))?;
    let install = match (placed, own) {
        (Some(Placed::File(_)), Some(Ok(install))) => (install.clone(), Placed::File(install.binary)),
        (Some(Placed::Download(pin)), _) => {
            let install = ClaudeInstall {
                binary: PathBuf::new(),
                version: source.document.version.clone(),
                sha256: pin.sha256.clone(),
            };
            (install, Placed::Download(pin))
        }
        (_, Some(Err(refused))) => {
            let glibc = setting(env, "WORDPERCH_CLAUDE_GLIBC");
            let refused = format!("The chosen Claude program is refused: {}", refused.reason());
            return waiting(if glibc.is_some() { &refused } else { NO_LIBRARIES });
        }
        _ => return waiting(VENDOR_WAITING),
    };
    let (install, program) = install;
    let mut recipe = source.document.harness(&platform)?;
    recipe.version.clone_from(&install.version);
    recipe.sha256 = Some(install.sha256.clone());
    if let Placed::File(_) = program {
        "local".clone_into(&mut recipe.source);
    }
    let unmanaged = matches!(program, Placed::File(_));
    let glibc = setting(env, "WORDPERCH_CLAUDE_GLIBC").map(PathBuf::from);
    let trust = setting(env, "WORDPERCH_CLAUDE_TRUST_STORE").unwrap_or_else(|| TRUST_STORE.to_owned());
    let build = recipes.build(&source, recipe, &platform, program, glibc)?;
    let Some(libraries) = build.libraries else {
        return waiting(NO_LIBRARIES);
    };
    Some(HarnessPlan {
        recipe: build.recipe,
        source: build.source,
        layout: layout(libraries, platform, PathBuf::from(trust), Arc::clone(&launcher)),
        helper: Arc::new(move || {
            let sha256 = wordperch_agents::sha256(&launcher().ok()?);
            Some(Helper {
                label: LAUNCH_LABEL,
                sha256,
            })
        }),
        smoke: qualification(
            runtime.clone(),
            install,
            Arc::clone(&hosting.prepare),
            Arc::clone(&hosting.proxy),
            harnesses,
        ),
        unmanaged,
    })
}

pub fn qualification(
    runtime: AgentRuntime,
    install: ClaudeInstall,
    prepare: ImageFn,
    proxy: ProxyFn,
    harnesses: Arc<dyn Harnesses>,
) -> SmokeFn {
    Arc::new(move |image: String| {
        let (runtime, install) = (runtime.clone(), install.clone());
        let (prepare, proxy, harnesses) = (Arc::clone(&prepare), Arc::clone(&proxy), Arc::clone(&harnesses));
        Box::pin(async move {
            match harnesses.find(PROVIDER).await {
                Ok(harness) => qualify(runtime, install, prepare, proxy, harness, &image).await,
                Err(fault) => vec![format!("Claude did not start: {fault}")],
            }
        })
    })
}

async fn qualify(
    runtime: AgentRuntime,
    install: ClaudeInstall,
    prepare: ImageFn,
    proxy: ProxyFn,
    harness: Arc<Loaded>,
    image: &str,
) -> Vec<String> {
    let did_not_start = |message: &str| vec![format!("Claude did not start: {message}")];
    let prepare_image = match prepare().await {
        Ok(image) => image,
        Err(failure) => return did_not_start(failure.message()),
    };
    let containers = match ClaudeContainers::new(runtime.clone(), image, &prepare_image, proxy, None) {
        Ok(containers) => containers,
        Err(failure) => return did_not_start(failure.message()),
    };
    let Ok(id) = wordperch_store::uuid() else {
        return did_not_start("no random id");
    };
    let reader = format!("qualification-{id}");
    let checked = checks(&runtime, &containers, &install, harness, &reader).await;
    drop(containers.remove_volume(&reader).await);
    match checked {
        Ok(failures) => failures,
        Err(message) => did_not_start(&message),
    }
}

async fn checks(
    runtime: &AgentRuntime,
    containers: &ClaudeContainers,
    install: &ClaudeInstall,
    harness: Arc<Loaded>,
    reader: &str,
) -> Result<Vec<String>, String> {
    let volume = containers.volume(reader).await.map_err(|f| f.message().to_owned())?;
    let run = containers
        .sandbox_run(&volume, Step::Version, &["--version".to_owned()], &"0".repeat(32))
        .await
        .map_err(|f| f.message().to_owned())?;
    let process = runtime.start(&run).await.map_err(|e| e.message().to_owned())?;
    process.close_input().await;
    if let Some(stderr) = process.stderr() {
        tokio::spawn(crate::lines::all(stderr, 0));
    }
    let mut printed = Vec::new();
    if let Some(stdout) = process.stdout() {
        drop(stdout.take(4096).read_to_end(&mut printed).await);
    }
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    let program = Program {
        containers: containers.clone(),
        version: install.version.clone(),
        sha256: install.sha256.clone(),
        volume,
        harness,
        runs: None,
    };
    let account = super::session::account(&program, &Times::default())
        .await
        .map_err(|f| f.message().to_owned())?;
    let mut failures = Vec::new();
    if !String::from_utf8_lossy(&printed).contains(&install.version) {
        failures.push("Claude reported another version".to_owned());
    }
    if account != AccountState::SignedOut {
        failures.push("Claude did not report signed out in an empty volume".to_owned());
    }
    Ok(failures)
}
