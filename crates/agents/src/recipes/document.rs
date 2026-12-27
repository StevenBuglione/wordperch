use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::programs::{LIBRARY_SOURCE, Program, Text, program};
use super::{HOST, HarnessRecipe, LaunchMode, SignInMethod};
use crate::{Refused, matches, pattern};

pub const FORMAT: u64 = 1;
pub const MEDIA_TYPE: &str = "application/vnd.wordperch.agent.recipe.v1+json";
pub const MAX_BYTES: usize = 64 * 1024;
pub const AMD64: &str = "linux/amd64";
pub const ARM64: &str = "linux/arm64";
pub const PLATFORMS: [&str; 2] = [AMD64, ARM64];

const MAX_HOSTS: usize = 32;
const MAX_LIBRARIES: usize = 8;
const MAX_FILES: usize = 32;
const MIN_MEMORY_MIB: i64 = 256;
const MIN_PROCESSES: i64 = 16;

static VERSION: LazyLock<Option<Regex>> =
    LazyLock::new(|| pattern("^(0|[1-9][0-9]{0,8})(\\.(0|[1-9][0-9]{0,8})){1,3}$"));
static CHECKSUM: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^(?:[0-9a-f]{64}|[0-9a-f]{128})$"));
static ADDRESS: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^https?://[A-Za-z0-9._:/+~-]{1,300}$"));
static LOOPBACK: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^http://127\\.0\\.0\\.1:[0-9]{1,5}/"));
static LIBRARY: LazyLock<Option<Regex>> =
    LazyLock::new(|| pattern("^[A-Za-z0-9][A-Za-z0-9_+-]{0,60}\\.so(\\.[0-9]{1,4}){0,3}$"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Addresses {
    #[default]
    Official,
    LoopbackForTests,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub source: String,
    pub sha256: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub source: String,
    pub sha256: String,
    pub libraries: Vec<Library>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<Companion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Companion {
    pub name: String,
    pub source: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    #[serde(rename = "memoryMiB")]
    pub memory_mib: i64,
    pub processes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Document {
    pub format: u64,
    pub program: String,
    pub version: String,
    pub revision: u32,
    pub minimum_wordperch: String,
    pub downloads: BTreeMap<String, Download>,
    pub unavailable: BTreeMap<String, String>,
    pub hosts: Vec<String>,
    pub tools: Vec<String>,
    pub sign_in: SignInMethod,
    pub launch: LaunchMode,
    pub limits: Limits,
}

fn numbers(version: &str) -> [u64; 4] {
    let mut parts = [0; 4];
    for (part, text) in parts.iter_mut().zip(version.split('.')) {
        *part = text.parse().unwrap_or(0);
    }
    parts
}

pub fn compare_versions(a: &str, b: &str) -> Ordering {
    numbers(a).cmp(&numbers(b))
}

pub fn loader(platform: &str) -> Option<(&'static str, &'static str)> {
    match platform {
        AMD64 => Some(("lib64", "ld-linux-x86-64.so.2")),
        ARM64 => Some(("lib", "ld-linux-aarch64.so.1")),
        _ => None,
    }
}

impl Document {
    pub fn parse(bytes: &[u8], expected: &str, addresses: Addresses) -> Result<Self, Refused> {
        if bytes.len() > MAX_BYTES {
            return Err(Refused::new("The recipe is larger than 64 KB"));
        }
        let unreadable = || Refused::new("The recipe isn't readable");
        let loose: Value = serde_json::from_slice(bytes).map_err(|_| unreadable())?;
        let format = loose.get("format").and_then(Value::as_u64).ok_or_else(unreadable)?;
        if format > FORMAT {
            return Err(Refused::new(format!(
                "The recipe uses format {format}, and this WordPerch reads format {FORMAT}. Update WordPerch to use it"
            )));
        }
        if format < FORMAT {
            return Err(unreadable());
        }
        let document: Self = serde_json::from_slice(bytes).map_err(|e| refused_field(&e.to_string()))?;
        let known = program(&document.program).filter(|p| p.id == expected).ok_or_else(|| {
            Refused::new(format!(
                "The recipe is for {}, not {expected}",
                crate::take(&document.program, 40)
            ))
        })?;
        document.check(known, addresses)?;
        Ok(document)
    }

    pub(super) fn check(&self, known: &Program, addresses: Addresses) -> Result<(), Refused> {
        if !matches(&VERSION, &self.version) || !matches(&VERSION, &self.minimum_wordperch) || self.revision == 0 {
            return Err(Refused::new("The recipe's version numbers aren't valid"));
        }
        self.check_grants(known)?;
        for platform in self.downloads.keys().chain(self.unavailable.keys()) {
            if !PLATFORMS.contains(&platform.as_str()) {
                return Err(Refused::new(format!(
                    "The recipe names a platform this WordPerch doesn't know: {}",
                    crate::take(platform, 40)
                )));
            }
        }
        for platform in PLATFORMS {
            if self.downloads.contains_key(platform) == self.unavailable.contains_key(platform) {
                return Err(Refused::new(format!(
                    "The recipe must offer {platform} or say why it doesn't"
                )));
            }
        }
        if self
            .unavailable
            .values()
            .any(|why| why.trim().is_empty() || why.chars().count() > 200 || why.chars().any(char::is_control))
        {
            return Err(Refused::new(
                "The recipe's reason for a missing platform isn't readable",
            ));
        }
        if self.downloads.is_empty() {
            return Err(Refused::new("The recipe offers no download"));
        }
        for (platform, download) in &self.downloads {
            download.check(known, platform, addresses)?;
        }
        Ok(())
    }

    fn check_grants(&self, known: &Program) -> Result<(), Refused> {
        let more = |what: &str| {
            Err(Refused::new(format!(
                "The recipe asks for {what} than this WordPerch allows {}",
                known.name
            )))
        };
        if self.launch != known.launch || self.sign_in != known.sign_in {
            return Err(Refused::new(format!(
                "The recipe starts {} or signs in to it in a way this WordPerch doesn't support",
                known.name
            )));
        }
        if !self.tools.is_empty() {
            return more("more tools");
        }
        if self.hosts.is_empty() || self.hosts.len() > MAX_HOSTS || !distinct(&self.hosts) {
            return Err(Refused::new("The recipe's list of hosts isn't valid"));
        }
        let within = |host: &String| {
            let bare = host.strip_prefix("*.").unwrap_or(host);
            matches(&HOST, host)
                && known.domains.iter().any(|domain| {
                    bare == *domain
                        || bare
                            .strip_suffix(domain.as_ref())
                            .is_some_and(|before| before.ends_with('.'))
                })
        };
        if !self.hosts.iter().all(within) {
            return more("more of the network");
        }
        if self.limits.memory_mib > known.memory_mib || self.limits.processes > known.processes {
            return more("more memory or processes");
        }
        if self.limits.memory_mib < MIN_MEMORY_MIB || self.limits.processes < MIN_PROCESSES {
            return Err(Refused::new("The recipe's limits are too low to start the program"));
        }
        Ok(())
    }

    pub fn order(&self, other: &Self) -> Ordering {
        compare_versions(&self.version, &other.version).then(self.revision.cmp(&other.revision))
    }

    pub fn suits(&self, wordperch: &str) -> bool {
        compare_versions(&self.minimum_wordperch, wordperch) != Ordering::Greater
    }

    pub fn harness(&self, platform: &str) -> Option<HarnessRecipe> {
        let download = self.downloads.get(platform)?;
        Some(HarnessRecipe {
            program: self.program.clone(),
            version: self.version.clone(),
            source: download.source.clone(),
            sha256: Some(download.sha256.clone()),
            signature: None,
            base_image: None,
            launch: self.launch,
            egress: self.hosts.clone(),
            tools: self.tools.clone(),
            sign_in: self.sign_in,
            unmodified: true,
            libraries: Vec::new(),
            companions: Vec::new(),
        })
    }

    pub fn recipe(&self) -> Option<HarnessRecipe> {
        self.downloads.keys().find_map(|platform| self.harness(platform))
    }

    pub fn missing(&self, platform: &str) -> String {
        let known = program(&self.program);
        let name = known.as_ref().map_or(self.program.as_str(), |p| p.name.as_ref());
        let version = &self.version;
        match self.unavailable.get(platform) {
            Some(why) => format!("{name} {version} isn't available for this server's processor ({platform}): {why}"),
            None => format!(
                "{name} {version} isn't available for this server's processor ({platform}): This recipe has no download for it"
            ),
        }
    }
}

impl Download {
    fn check(&self, known: &Program, platform: &str, addresses: Addresses) -> Result<(), Refused> {
        if !official(&self.source, &known.sources, addresses) {
            return Err(Refused::new(format!(
                "The recipe's download isn't at {}'s official address",
                known.vendor
            )));
        }
        self.check_companions(known, addresses)?;
        let companions = self.companions.iter().map(|c| &c.sha256);
        let checksums = self.libraries.iter().map(|l| &l.sha256).chain(companions);
        let checksums = checksums.chain([&self.sha256]);
        if !checksums.into_iter().all(|sum| matches(&CHECKSUM, sum)) {
            return Err(Refused::new(
                "The recipe has a checksum that isn't a SHA-256 or a SHA-512",
            ));
        }
        self.check_libraries(known, platform, addresses)
    }

    fn check_companions(&self, known: &Program, addresses: Addresses) -> Result<(), Refused> {
        let names: Vec<&String> = self.companions.iter().map(|companion| &companion.name).collect();
        let allowed = self.companions.iter().all(|companion| {
            known.companions.iter().any(|name| *name == companion.name)
                && official(&companion.source, &known.sources, addresses)
        });
        if allowed && distinct(&names) {
            return Ok(());
        }
        Err(Refused::new(format!(
            "The recipe adds a companion program {} doesn't use",
            known.name
        )))
    }

    fn check_libraries(&self, known: &Program, platform: &str, addresses: Addresses) -> Result<(), Refused> {
        if self.libraries.is_empty() {
            return Ok(());
        }
        if !known.needs_libraries {
            return Err(Refused::new(format!(
                "The recipe adds libraries {} doesn't use",
                known.name
            )));
        }
        let from_debian = |library: &Library| {
            official(&library.source, &[LIBRARY_SOURCE], addresses)
                && std::path::Path::new(&library.source).extension() == Some("deb".as_ref())
        };
        if self.libraries.len() > MAX_LIBRARIES || !self.libraries.iter().all(from_debian) {
            return Err(Refused::new(
                "The recipe's libraries aren't packages from Debian's snapshot archive",
            ));
        }
        let files: Vec<&String> = self.libraries.iter().flat_map(|l| &l.files).collect();
        let named = files.iter().all(|file| matches(&LIBRARY, file));
        let loads = loader(platform).is_some_and(|(_, name)| files.iter().any(|file| *file == name));
        if !named || !loads || files.len() > MAX_FILES || !distinct(&files) {
            return Err(Refused::new("The recipe's list of library files isn't valid"));
        }
        Ok(())
    }
}

fn official(address: &str, prefixes: &[Text], addresses: Addresses) -> bool {
    matches(&ADDRESS, address)
        && !address.split('/').any(|part| part == "..")
        && (prefixes.iter().any(|prefix| address.starts_with(prefix.as_ref()))
            || (addresses == Addresses::LoopbackForTests && matches(&LOOPBACK, address)))
}

fn distinct<T: Ord>(items: &[T]) -> bool {
    items.iter().collect::<std::collections::BTreeSet<_>>().len() == items.len()
}

fn refused_field(problem: &str) -> Refused {
    let quoted = |prefix: &str| {
        problem
            .strip_prefix(prefix)
            .and_then(|rest| rest.split('`').next())
            .map(|name| crate::take(name, 40))
    };
    if let Some(name) = quoted("unknown field `") {
        return Refused::new(format!(
            "The recipe has a field this WordPerch doesn't know: {name}. Update WordPerch to use it"
        ));
    }
    if let Some(name) = quoted("missing field `") {
        return Refused::new(format!("The recipe doesn't say its {name}"));
    }
    Refused::new("The recipe isn't readable")
}
