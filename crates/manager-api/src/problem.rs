use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::answer::{KeptWrites, Release};
use crate::step::Step;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exit {
    Unexpected = 1,
    Arguments = 2,
    BundleRefused = 3,
    NotReadyForIt = 4,
    Busy = 5,
    WentBack = 6,
    NotRunning = 7,
}

impl Exit {
    pub const fn status(self) -> u8 {
        match self {
            Self::Unexpected => 1,
            Self::Arguments => 2,
            Self::BundleRefused => 3,
            Self::NotReadyForIt => 4,
            Self::Busy => 5,
            Self::WentBack => 6,
            Self::NotRunning => 7,
        }
    }
}

macro_rules! codes {
    ($($code:ident { $exit:ident, retry: $retry:literal, person: $person:literal, cause: $cause:literal, fix: $fix:expr })*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        pub enum Code {
            $($code),*
        }

        impl Code {
            pub const ALL: &[Self] = &[$(Self::$code),*];

            pub const fn exit(self) -> Exit {
                match self {
                    $(Self::$code => Exit::$exit),*
                }
            }

            pub const fn safe_to_retry(self) -> bool {
                match self {
                    $(Self::$code => $retry),*
                }
            }

            pub const fn needs_person(self) -> bool {
                match self {
                    $(Self::$code => $person),*
                }
            }

            pub const fn cause(self) -> &'static str {
                match self {
                    $(Self::$code => $cause),*
                }
            }

            pub const fn fix(self) -> Option<&'static str> {
                match self {
                    $(Self::$code => $fix),*
                }
            }
        }
    };
}

codes! {
    BadArguments { Arguments, retry: false, person: false,
        cause: "The command line has a mistake.", fix: Some("wordperch --help") }
    BundleMissing { BundleRefused, retry: false, person: false,
        cause: "There is no bundle at that path, or it can't be read.", fix: None }
    BundleDamaged { BundleRefused, retry: false, person: false,
        cause: "The file isn't a whole WordPerch bundle. A download may have stopped early, or something changed it. Get it again.", fix: None }
    BundleUnsigned { BundleRefused, retry: false, person: true,
        cause: "Nobody has signed this bundle. It is a local build, or someone removed the signature. Add --unsigned only if you built it or trust where it came from.", fix: None }
    BundleSignatureUnknown { BundleRefused, retry: false, person: true,
        cause: "The signature doesn't match the bundle, or it was made with a key this installation doesn't trust.", fix: None }
    BundleForAnotherComputer { BundleRefused, retry: false, person: false,
        cause: "The bundle was built for another system or processor. Get the one for this computer.", fix: None }
    BundleTooNew { BundleRefused, retry: false, person: false,
        cause: "The bundle uses a format this manager doesn't know. Use the manager that comes inside the bundle.", fix: None }
    BundleOlder { BundleRefused, retry: false, person: false,
        cause: "The bundle is older than the version installed. An update only goes forward.", fix: Some("wordperch rollback") }
    BundleCantOpenData { BundleRefused, retry: false, person: false,
        cause: "Your data was last used by a version whose database this bundle can't open.", fix: None }
    KeyUnreadable { BundleRefused, retry: false, person: false,
        cause: "The key file isn't a cosign public key (ECDSA P-256).", fix: None }
    NotInstalled { NotReadyForIt, retry: false, person: false,
        cause: "WordPerch isn't installed in this folder.", fix: Some("wordperch install --file <bundle>") }
    OtherVersionInstalled { NotReadyForIt, retry: false, person: false,
        cause: "Another version is installed here already. Installing never replaces one.", fix: Some("wordperch update --file <bundle>") }
    NothingToGoBackTo { NotReadyForIt, retry: false, person: false,
        cause: "There is no earlier version to return to. One is kept after each update.", fix: None }
    NoUserServices { NotReadyForIt, retry: true, person: true,
        cause: "systemd isn't running services for this user. Sign in to the computer directly or over SSH instead of using su or sudo.", fix: Some("systemctl --user status") }
    PortInUse { NotReadyForIt, retry: true, person: false,
        cause: "Another program is using WordPerch's port.", fix: Some("wordperch install --file <bundle> --port <another port>") }
    DiskSpace { NotReadyForIt, retry: true, person: true,
        cause: "There isn't enough free space for the new version and a backup of your data.", fix: None }
    FolderRefused { NotReadyForIt, retry: false, person: true,
        cause: "The folder isn't one WordPerch may use: it must belong to you, not be a link and be empty or hold a WordPerch installation.", fix: None }
    UnexpectedFiles { NotReadyForIt, retry: false, person: true,
        cause: "There are files the manager didn't make, so it deleted nothing. Move them away, then try again.", fix: None }
    ConfirmationNeeded { NotReadyForIt, retry: true, person: true,
        cause: "Deleting the books and data can't be undone, so a person has to confirm it.", fix: None }
    RunningAsRoot { NotReadyForIt, retry: false, person: false,
        cause: "WordPerch installs for one person, without administrator rights. Run it as that person, without sudo.", fix: None }
    Busy { Busy, retry: true, person: false,
        cause: "WordPerch makes one change at a time.", fix: Some("wordperch status") }
    RehearsalFailed { WentBack, retry: false, person: false,
        cause: "The new version didn't work on a copy of your data, so nothing was switched. Your server never stopped.", fix: None }
    UpdateWentBack { WentBack, retry: false, person: false,
        cause: "The new version didn't become ready, so the version before is running again.", fix: Some("journalctl --user -u wordperch.service") }
    Interrupted { WentBack, retry: true, person: false,
        cause: "The computer or the update stopped before the switch, so the update was undone. The version before is running.", fix: None }
    RollbackUndone { WentBack, retry: false, person: false,
        cause: "The version before didn't become ready, so the newer one is running again.", fix: Some("journalctl --user -u wordperch.service") }
    ServerNotReady { NotRunning, retry: true, person: false,
        cause: "The server started but didn't become ready. Its log says why.", fix: Some("journalctl --user -u wordperch.service") }
    ServerDown { NotRunning, retry: true, person: true,
        cause: "Neither version became ready. Your data and its backups are complete.", fix: Some("journalctl --user -u wordperch.service") }
    BackupFailed { WentBack, retry: true, person: false,
        cause: "Your data couldn't be backed up, so nothing was switched. The version before is running.", fix: None }
    RecordUnreadable { Unexpected, retry: false, person: true,
        cause: "The installation's own records are damaged or were made by a newer manager.", fix: None }
    Failed { Unexpected, retry: true, person: false,
        cause: "Something on this computer refused a step WordPerch needs.", fix: None }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub step: Option<Step>,
    pub running: Option<Release>,
    pub kept: Option<KeptWrites>,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: Code,
    pub message: String,
    pub cause: String,
    pub fix: Option<String>,
    pub safe_to_retry: bool,
    pub needs_person: bool,
    pub details: Box<Details>,
}

impl Problem {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            cause: code.cause().to_owned(),
            fix: code.fix().map(str::to_owned),
            safe_to_retry: code.safe_to_retry(),
            needs_person: code.needs_person(),
            details: Box::default(),
        }
    }

    #[must_use]
    pub fn fixed_by(mut self, command: impl Into<String>) -> Self {
        self.fix = Some(command.into());
        self
    }

    #[must_use]
    pub fn because(mut self, cause: impl Into<String>) -> Self {
        self.cause = cause.into();
        self
    }

    #[must_use]
    pub fn at(mut self, step: Step) -> Self {
        self.details.step = Some(step);
        self
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Problem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_explains_itself_in_whole_sentences() {
        for code in Code::ALL {
            assert!(code.cause().ends_with('.'), "{code:?}");
            assert!(code.cause().len() > 20, "{code:?}");
            assert!(code.fix().is_none_or(|fix| !fix.trim().is_empty()), "{code:?}");
            assert!((1..=7).contains(&code.exit().status()), "{code:?}");
        }
    }

    #[test]
    fn codes_are_stable_snake_case_words() {
        let names: Vec<String> = Code::ALL
            .iter()
            .map(|code| serde_json::to_value(code).unwrap().as_str().unwrap().to_owned())
            .collect();
        assert!(
            names
                .iter()
                .all(|name| name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
        );
        assert!(names.contains(&"bundle_signature_unknown".to_owned()));
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }
}
