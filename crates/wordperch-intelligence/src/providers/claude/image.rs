//! Claude's image (Kotlin `AnthropicBuilds`, `ClaudeInstall`, `ClaudeImage`, `AgentImages.claudePlan` and
//! `claudeQualification`, #175): built from the installation the owner chose with `WORDPERCH_CLAUDE_PROGRAM`, which
//! must be one of Anthropic's published builds, unwrapped and unpatched. Nothing is downloaded, and the owner updates
//! the program ("Unmanaged"); WordPerch checks, sandboxes and qualifies it.

use std::collections::BTreeMap;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sha2::Digest as _;
use tokio::io::AsyncReadExt as _;
use wordperch_agents::host::{Env, Hosting, ProxyFn, VENDOR_WAITING};
use wordperch_agents::images::{ImageLayout, LayoutFn, ProgramSource, SmokeFn};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::TarEntry;
use wordperch_agents::updates::HarnessPlan;

use super::containers::{ClaudeContainers, Program};
use super::{BINARY, ClaudeAccount, LABEL, LAUNCH, LAUNCH_LABEL, Times};

/// Anthropic's published SHA-256 of each qualified Linux x64 build, from
/// `https://downloads.claude.ai/claude-code-releases/<version>/manifest.json`. A new version is added only after it
/// passes the isolation and canary checks again.
pub fn anthropic_builds() -> BTreeMap<String, String> {
    BTreeMap::from([(
        "2.1.337".to_owned(),
        "e102f5752019657477a0f39f9c8eed2bab7bf99e6adbbe4be10f939a8990e282".to_owned(),
    )])
}

/// The C library files Claude needs, beside the loader.
pub const LIBRARIES: [&str; 5] = ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1"];
const LOADERS: [&str; 2] = ["/lib64/ld-linux-x86-64.so.2", "/lib/ld-linux-aarch64.so.1"];
const TRUST_STORE: &str = "/etc/ssl/certs/ca-certificates.crt";

/// Why a candidate is not Anthropic's unmodified, qualified program (Kotlin `BinaryRefusal`).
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
    /// Safe to show a reader.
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

/// A verified official program: the digest is checked on the resolved file.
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

/// Checks `candidate` against Anthropic's `published` builds (Kotlin `ClaudeInstall.verify`).
pub fn verify(candidate: &Path, published: &BTreeMap<String, String>) -> Result<ClaudeInstall, BinaryRefusal> {
    let real = std::fs::canonicalize(candidate).map_err(|_| BinaryRefusal::Missing)?;
    let meta = std::fs::symlink_metadata(&real).map_err(|_| BinaryRefusal::Missing)?;
    let mode = meta.permissions().mode();
    if !meta.is_file() || mode & 0o111 == 0 {
        return Err(BinaryRefusal::NotAFile);
    }
    if mode & 0o022 != 0 {
        return Err(BinaryRefusal::SharedWrite);
    }
    let mut digest = sha2::Sha256::new();
    let mut file = std::fs::File::open(&real).map_err(|_| BinaryRefusal::NotAFile)?;
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => digest.update(&buffer[..n]),
            Err(_) => return Err(BinaryRefusal::NotAFile),
        }
    }
    let hex = crate::providers::hex(&digest.finalize());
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

/// The ELF program interpreter, or `None` if the file is not a 64-bit little-endian ELF with one.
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

/// Everything but the program: folders, the loader and libraries, the trust store and the user entry.
pub fn runtime_files(glibc: &Path, trust_store: &Path) -> Result<Vec<TarEntry>, String> {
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
    files.push(entry(
        "lib64/ld-linux-x86-64.so.2",
        Some(read(&glibc.join("ld-linux-x86-64.so.2"))?),
        0x1ed,
    )?);
    for library in LIBRARIES {
        files.push(entry(
            &format!("lib/{library}"),
            Some(read(&glibc.join(library))?),
            0x1ed,
        )?);
    }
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

/// The launcher's bytes, read only when the image is built.
pub type LauncherFn = Arc<dyn Fn() -> Result<Vec<u8>, String> + Send + Sync>;

/// Claude's image around the unmodified `binary`: the runtime files, the program at [`BINARY`] with its digest as
/// [`LABEL`], and the launcher at [`LAUNCH`] with its digest as [`LAUNCH_LABEL`]. Every run checks both.
pub fn layout(glibc: PathBuf, trust_store: PathBuf, launcher: LauncherFn) -> LayoutFn {
    Arc::new(move |binary: &[u8]| {
        let mut files = runtime_files(&glibc, &trust_store)?;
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

/// The launcher built with the server for the engine's architecture (`claudelaunch-linux-<arch>`, beside the egress
/// proxy). Refused when this server was built without it.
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

/// Claude's plan (Kotlin `AgentImages.claudePlan`) with Anthropic's published builds.
pub fn plan(runtime: &AgentRuntime, env: &Env, hosting: &Hosting) -> Option<HarnessPlan> {
    plan_with(
        runtime,
        env,
        hosting,
        &anthropic_builds(),
        bundled_launcher(runtime.clone()),
    )
}

/// Claude's plan checked against `published`, with `launcher` for the image. It waits, with the reason, until the
/// owner chose a program and the C library; a refused choice leaves Claude's image as it is.
pub fn plan_with(
    runtime: &AgentRuntime,
    env: &Env,
    hosting: &Hosting,
    published: &BTreeMap<String, String>,
    launcher: LauncherFn,
) -> Option<HarnessPlan> {
    let declared = wordperch_agents::recipes::claude().recipe?;
    let waiting = |reason: &str| Some(HarnessPlan::waiting(declared.image_recipe().ok()?, reason));
    let Some(chosen) = setting(env, "WORDPERCH_CLAUDE_PROGRAM") else {
        return waiting(VENDOR_WAITING);
    };
    let Some(glibc) = setting(env, "WORDPERCH_CLAUDE_GLIBC") else {
        return waiting("Set WORDPERCH_CLAUDE_GLIBC to the folder holding the C library Claude needs");
    };
    let trust = setting(env, "WORDPERCH_CLAUDE_TRUST_STORE").unwrap_or_else(|| TRUST_STORE.to_owned());
    let install = match verify(Path::new(&chosen), published) {
        Ok(install) => install,
        Err(refused) => return waiting(&format!("The chosen Claude program is refused: {}", refused.reason())),
    };
    let mut recipe = declared.clone();
    recipe.version.clone_from(&install.version);
    recipe.sha256 = Some(install.sha256.clone());
    "local".clone_into(&mut recipe.source);
    Some(HarnessPlan {
        recipe: recipe.image_recipe().ok()?,
        source: ProgramSource::Local(install.binary.clone()),
        layout: layout(PathBuf::from(glibc), PathBuf::from(trust), launcher),
        smoke: qualification(
            runtime.clone(),
            install,
            Arc::clone(&hosting.prepare),
            Arc::clone(&hosting.proxy),
        ),
        unmanaged: true,
    })
}

/// Claude's check before a new image goes live (#154). It needs no account: the image reports the install's version,
/// and Claude reports signed out in an empty volume.
pub fn qualification(runtime: AgentRuntime, install: ClaudeInstall, prepare: ImageFn, proxy: ProxyFn) -> SmokeFn {
    Arc::new(move |image: String| {
        let (runtime, install) = (runtime.clone(), install.clone());
        let (prepare, proxy) = (Arc::clone(&prepare), Arc::clone(&proxy));
        Box::pin(async move { qualify(runtime, install, prepare, proxy, &image).await })
    })
}

async fn qualify(
    runtime: AgentRuntime,
    install: ClaudeInstall,
    prepare: ImageFn,
    proxy: ProxyFn,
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
    let Ok(id) = wordperch_accounts::uuid() else {
        return did_not_start("no random id");
    };
    let reader = format!("qualification-{id}");
    let checked = checks(&runtime, &containers, &install, &reader).await;
    let _ = containers.remove_volume(&reader).await;
    match checked {
        Ok(failures) => failures,
        Err(message) => did_not_start(&message),
    }
}

async fn checks(
    runtime: &AgentRuntime,
    containers: &ClaudeContainers,
    install: &ClaudeInstall,
    reader: &str,
) -> Result<Vec<String>, String> {
    let volume = containers.volume(reader).await.map_err(|f| f.message().to_owned())?;
    let run = containers
        .sandbox_run(&volume, &["--version".to_owned()], "0")
        .await
        .map_err(|f| f.message().to_owned())?;
    let process = runtime.start(&run).await.map_err(|e| e.message().to_owned())?;
    process.close_input().await;
    if let Some(stderr) = process.stderr() {
        tokio::spawn(crate::providers::lines::all(stderr, 0));
    }
    let mut printed = Vec::new();
    if let Some(stdout) = process.stdout() {
        let _ = stdout.take(4096).read_to_end(&mut printed).await;
    }
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    let program = Program {
        containers: containers.clone(),
        version: install.version.clone(),
        sha256: install.sha256.clone(),
        volume,
        runs: None,
    };
    let account = super::session::account(&program, &Times::default())
        .await
        .map_err(|f| f.message().to_owned())?;
    let mut failures = Vec::new();
    if !String::from_utf8_lossy(&printed).contains(&install.version) {
        failures.push("Claude reported another version".to_owned());
    }
    if account != ClaudeAccount::SignedOut {
        failures.push("Claude did not report signed out in an empty volume".to_owned());
    }
    Ok(failures)
}
