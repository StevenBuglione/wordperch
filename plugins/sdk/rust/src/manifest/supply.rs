use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

const PLATFORMS: [&str; 2] = ["linux/amd64", "linux/arm64"];
const MOST_MEMORY_MIB: i64 = 2048;
const LEAST_MEMORY_MIB: i64 = 256;
const MOST_PROCESSES: i64 = 256;
const LEAST_PROCESSES: i64 = 16;
const MOST_HOSTS: usize = 32;
const MOST_ENVIRONMENT: usize = 40;
const MOST_ARGUMENTS: usize = 40;
const LONGEST: usize = 4096;
const KEPT_BY_WORDPERCH: [&str; 7] = [
    "HOME",
    "TMPDIR",
    "PATH",
    "LANG",
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "SSL_CERT_FILE",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Supply {
    pub name: String,
    pub vendor: String,
    pub terms: String,
    pub version: String,
    #[serde(default = "version_arguments", skip_serializing_if = "is_version")]
    pub version_arguments: Vec<String>,
    pub downloads: BTreeMap<String, Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive_member: Option<String>,
    pub hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
    pub tasks: Vec<String>,
    pub limits: SupplyLimits,
    pub sign_in: ProgramSignIn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_out: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub source: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub libraries: Vec<LibrarySource>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibrarySource {
    pub source: String,
    pub sha256: String,
    pub files: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyLimits {
    #[serde(rename = "memoryMiB")]
    pub memory_mib: i64,
    pub processes: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum ProgramSignIn {
    None,
    PasteCode { arguments: Vec<String>, host: String },
    DeviceCode { arguments: Vec<String>, host: String },
}

impl ProgramSignIn {
    pub fn host(&self) -> Option<&str> {
        match self {
            Self::None => None,
            Self::PasteCode { host, .. } | Self::DeviceCode { host, .. } => Some(host),
        }
    }

    pub fn arguments(&self) -> &[String] {
        match self {
            Self::None => &[],
            Self::PasteCode { arguments, .. } | Self::DeviceCode { arguments, .. } => arguments,
        }
    }
}

fn version_arguments() -> Vec<String> {
    vec!["--version".to_owned()]
}

fn is_version(arguments: &[String]) -> bool {
    matches!(arguments, [only] if only == "--version")
}

fn label(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= 60 && !text.chars().any(char::is_control)
}

fn address(text: &str) -> bool {
    text.len() <= 300
        && text
            .strip_prefix("https://")
            .is_some_and(|rest| rest.split('/').next().is_some_and(host))
        && !text.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn host(text: &str) -> bool {
    text.len() <= 253
        && text.contains('.')
        && text.split('.').all(|part| {
            (1..=63).contains(&part.len())
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

fn checksum(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn file(text: &str) -> bool {
    (1..=80).contains(&text.len())
        && text.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
}

fn variable(name: &str) -> bool {
    let shaped = (1..=60).contains(&name.len())
        && name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    shaped && !KEPT_BY_WORDPERCH.contains(&name) && !name.ends_with("_PROXY")
}

fn arguments(list: &[String]) -> bool {
    list.len() <= MOST_ARGUMENTS && list.iter().all(|text| text.len() <= LONGEST && !text.contains('\0'))
}

fn distinct(list: &[String]) -> bool {
    list.iter().collect::<BTreeSet<_>>().len() == list.len()
}

fn unfetchable(platform: &str, source: &str, sha256: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !address(source) {
        out.push(format!(
            "harness.supply.downloads.{platform} needs the vendor's https address"
        ));
    }
    if !checksum(sha256) {
        out.push(format!(
            "harness.supply.downloads.{platform} needs the download's SHA-256, 64 lowercase hex digits"
        ));
    }
    out
}

impl Supply {
    pub fn problems(&self, account: bool) -> Vec<String> {
        let mut out = Vec::new();
        for (field, text) in [("name", &self.name), ("vendor", &self.vendor)] {
            if !label(text) {
                out.push(format!("harness.supply.{field} must be 1 to 60 characters"));
            }
        }
        if !address(&self.terms) {
            out.push("harness.supply.terms must be the https address of the vendor's terms".into());
        }
        self.downloaded(&mut out);
        self.sandboxed(&mut out);
        self.signed_in(account, &mut out);
        out
    }

    fn downloaded(&self, out: &mut Vec<String>) {
        if self.downloads.is_empty() {
            out.push("harness.supply.downloads must name the vendor's download for linux/amd64 or linux/arm64".into());
        }
        for (platform, download) in &self.downloads {
            if !PLATFORMS.contains(&platform.as_str()) {
                out.push(format!(
                    "harness.supply.downloads has an unknown platform '{platform}'; use linux/amd64 or linux/arm64"
                ));
            }
            let libraries = download.libraries.iter().map(|one| (&one.source, &one.sha256));
            let files = libraries.chain([(&download.source, &download.sha256)]);
            out.extend(files.flat_map(|(source, sha256)| unfetchable(platform, source, sha256)));
        }
        if self.archive_member.as_deref().is_some_and(|member| !file(member)) {
            out.push("harness.supply.archiveMember must be the name of the program inside the .tar.gz".into());
        }
        if !arguments(&self.version_arguments) || self.version_arguments.is_empty() {
            out.push("harness.supply.versionArguments must make the program print its version".into());
        }
    }

    fn sandboxed(&self, out: &mut Vec<String>) {
        let named = |text: &String| host(text.strip_prefix("*.").unwrap_or(text));
        if self.hosts.is_empty()
            || self.hosts.len() > MOST_HOSTS
            || !distinct(&self.hosts)
            || !self.hosts.iter().all(named)
        {
            out.push(format!(
                "harness.supply.hosts must list 1 to {MOST_HOSTS} hosts the program needs, such as api.example.com"
            ));
        }
        if self.environment.len() > MOST_ENVIRONMENT || self.environment.values().any(|text| text.len() > LONGEST) {
            out.push(format!(
                "harness.supply.environment may hold {MOST_ENVIRONMENT} variables"
            ));
        }
        for wrong in self.environment.keys().filter(|name| !variable(name)) {
            out.push(format!("harness.supply.environment can't set '{wrong}'"));
        }
        if self.tasks.is_empty() || self.tasks.len() > 20 || !distinct(&self.tasks) {
            out.push("harness.supply.tasks must list the tasks the program can answer, such as explain".into());
        }
        let limits = self.limits;
        if !(LEAST_MEMORY_MIB..=MOST_MEMORY_MIB).contains(&limits.memory_mib)
            || !(LEAST_PROCESSES..=MOST_PROCESSES).contains(&limits.processes)
        {
            out.push(format!(
                "harness.supply.limits allows {LEAST_MEMORY_MIB} to {MOST_MEMORY_MIB} MiB and {LEAST_PROCESSES} to \
                 {MOST_PROCESSES} processes"
            ));
        }
    }

    fn signed_in(&self, account: bool, out: &mut Vec<String>) {
        if let Some(named) = self.sign_in.host() {
            if !host(named) {
                out.push("harness.supply.signIn.host must be the host of the vendor's sign-in page".into());
            }
            if self.sign_in.arguments().is_empty() || !arguments(self.sign_in.arguments()) {
                out.push("harness.supply.signIn.arguments must start the program's own sign-in".into());
            }
            if !account {
                out.push("a program with a sign-in needs harness.account, which says who is signed in".into());
            }
        } else if self.sign_out.is_some() {
            out.push("harness.supply.signOut needs a signIn".into());
        }
        if self
            .sign_out
            .as_ref()
            .is_some_and(|list| list.is_empty() || !arguments(list))
        {
            out.push("harness.supply.signOut must hold the program's own sign-out command".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply() -> Supply {
        let sha256 = "a".repeat(64);
        Supply {
            name: "Sample".into(),
            vendor: "Example Labs".into(),
            terms: "https://example.com/terms".into(),
            version: "1.0.0".into(),
            version_arguments: version_arguments(),
            downloads: BTreeMap::from([(
                "linux/amd64".into(),
                Source {
                    source: "https://downloads.example.com/sample".into(),
                    sha256,
                    libraries: Vec::new(),
                },
            )]),
            archive_member: None,
            hosts: vec!["api.example.com".into()],
            environment: BTreeMap::from([("SAMPLE_QUIET".into(), "1".into())]),
            tasks: vec!["explain".into()],
            limits: SupplyLimits {
                memory_mib: 512,
                processes: 64,
            },
            sign_in: ProgramSignIn::None,
            sign_out: None,
        }
    }

    #[test]
    fn a_complete_description_has_no_problems() {
        assert_eq!(supply().problems(false), Vec::<String>::new());
        let mut signed = supply();
        signed.sign_in = ProgramSignIn::DeviceCode {
            arguments: vec!["login".into()],
            host: "auth.example.com".into(),
        };
        signed.sign_out = Some(vec!["logout".into()]);
        assert_eq!(signed.problems(true), Vec::<String>::new());
        assert_eq!(
            signed.problems(false),
            ["a program with a sign-in needs harness.account, which says who is signed in"]
        );
    }

    #[test]
    fn a_download_needs_the_vendors_address_and_a_checksum() {
        let mut wrong = supply();
        for download in wrong.downloads.values_mut() {
            download.source = "http://downloads.example.com/sample".into();
            download.sha256 = "latest".into();
        }
        assert_eq!(
            wrong.problems(false),
            [
                "harness.supply.downloads.linux/amd64 needs the vendor's https address",
                "harness.supply.downloads.linux/amd64 needs the download's SHA-256, 64 lowercase hex digits",
            ]
        );
    }

    #[test]
    fn the_sandbox_cannot_be_loosened() {
        let mut wrong = supply();
        wrong.hosts = vec!["*".into()];
        wrong.environment = ["LD_PRELOAD", "HTTPS_PROXY", "HOME"]
            .map(|name| (name.to_owned(), "x".to_owned()))
            .into();
        wrong.limits.memory_mib = 1 << 20;
        assert_eq!(
            wrong.problems(false),
            [
                "harness.supply.hosts must list 1 to 32 hosts the program needs, such as api.example.com",
                "harness.supply.environment can't set 'HOME'",
                "harness.supply.environment can't set 'HTTPS_PROXY'",
                "harness.supply.environment can't set 'LD_PRELOAD'",
                "harness.supply.limits allows 256 to 2048 MiB and 16 to 256 processes",
            ]
        );
    }
}
