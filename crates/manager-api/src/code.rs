use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use wordperch_address_api::{Refusal, Trouble};

const HEAD: &str = "# Problems WordPerch can name

The command, the server's admin pages and this page take their problems from one list, [`code.rs`](../../../crates/manager-api/src/code.rs). This page is made from it. After changing the list, run the `wordperch-manager-cli` tests with `UPDATE_PUBLIC_API=1`.

`wordperch doctor` finds the ones an installed server can have, and [the server manager](server-manager.md#answers-for-people-and-programs) explains the answers. A command may give a more exact message or fix than the one here.

| Code | Likely cause | What fixes it | Safe to try again | Needs a person | Exit status |
| --- | --- | --- | --- | --- | --- |
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exit {
    Unexpected = 1,
    Arguments = 2,
    BundleRefused = 3,
    NotReadyForIt = 4,
    Busy = 5,
    WentBack = 6,
    NotRunning = 7,
    NeedsAttention = 8,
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
            Self::NeedsAttention => 8,
        }
    }
}

impl Exit {
    pub const ALL: [Self; 8] = [
        Self::Unexpected,
        Self::Arguments,
        Self::BundleRefused,
        Self::NotReadyForIt,
        Self::Busy,
        Self::WentBack,
        Self::NotRunning,
        Self::NeedsAttention,
    ];

    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Unexpected => "Something unexpected failed.",
            Self::Arguments => "The command line has a mistake.",
            Self::BundleRefused => "The bundle was refused. Nothing changed.",
            Self::NotReadyForIt => "The computer or the installation isn't ready for this. Nothing changed.",
            Self::Busy => "Another change is running.",
            Self::WentBack => "The change didn't work, and the version before is running.",
            Self::NotRunning => "The server isn't running or isn't ready.",
            Self::NeedsAttention => "The command worked. doctor found something broken, or setup isn't finished.",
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
    VersionBlocked { BundleRefused, retry: false, person: false,
        cause: "WordPerch's signed list of releases says not to use this version. Take a newer one.", fix: Some("wordperch updates") }
    ReleaseMissing { BundleRefused, retry: false, person: false,
        cause: "The list of releases names no such version for this computer. Without --version, the newest one is used.", fix: None }
    ReleaseListRefused { BundleRefused, retry: true, person: true,
        cause: "The list isn't signed with a key this installation trusts, it was changed, or an older one was sent again. Nothing was installed.", fix: None }
    ReleasesUnreachable { NotReadyForIt, retry: true, person: false,
        cause: "The page with the releases didn't answer, or the download stopped or doesn't match the signed list. Nothing was changed.", fix: None }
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
        cause: "The new version didn't become ready, so the version before is running again.", fix: Some("wordperch doctor") }
    Interrupted { WentBack, retry: true, person: false,
        cause: "The computer or the update stopped before the switch, so the update was undone. The version before is running.", fix: None }
    RollbackUndone { WentBack, retry: false, person: false,
        cause: "The version before didn't become ready, so the newer one is running again.", fix: Some("wordperch doctor") }
    ServerNotReady { NotRunning, retry: true, person: false,
        cause: "The server started but didn't become ready. WordPerch can look for the reason.", fix: Some("wordperch doctor") }
    ServerDown { NotRunning, retry: true, person: true,
        cause: "Neither version became ready. Your data and its backups are complete.", fix: Some("wordperch doctor") }
    UpdateBackupFailed { WentBack, retry: true, person: false,
        cause: "Your data couldn't be backed up, so nothing was switched. The version before is running.", fix: None }
    VersionChanged { NotReadyForIt, retry: true, person: false,
        cause: "A newer version is there, or this one is gone from the place new versions come from. Look at Updates again.", fix: Some("wordperch updates") }
    VersionSetAside { NotReadyForIt, retry: false, person: true,
        cause: "It didn't work here before, or someone went back from it. An admin can still start it by hand.", fix: Some("wordperch updates") }
    UpdatesElsewhere { NotReadyForIt, retry: false, person: true,
        cause: "This server can't replace itself. Update it the way it was installed.", fix: None }
    ManagerUnavailable { NotRunning, retry: true, person: false,
        cause: "The part of WordPerch that replaces the server didn't answer.", fix: Some("wordperch doctor --fix") }
    RequestRefused { NotReadyForIt, retry: false, person: false,
        cause: "A server can only ask for a version by its name. It can't pass a file, an address or a command.", fix: None }
    SourceRefused { NotReadyForIt, retry: false, person: false,
        cause: "Name a folder on this computer that holds WordPerch bundles and is apart from WordPerch's own.", fix: Some("wordperch updates --from <folder>") }
    UpdateFailed { WentBack, retry: true, person: true,
        cause: "The version before is running, and everyone's books and notes are safe. Open Updates to see why. WordPerch doesn't try that version again by itself.", fix: Some("wordperch status") }
    ProgramsDontStart { NotReadyForIt, retry: false, person: true,
        cause: "The bundle's programs need a standard Linux loader. NixOS has one only with programs.nix-ld.enable = true in its configuration. Nothing changed.", fix: None }
    OldServerRefused { NotReadyForIt, retry: false, person: true,
        cause: "The folder must hold a household server from before the manager, and its service must run from there. Nothing changed.", fix: None }
    OldServerNotReady { NotRunning, retry: true, person: false,
        cause: "WordPerch only takes over a server that works, so that it can compare the two. Start the old server first.", fix: Some("systemctl --user start wordperch-stable.service") }
    TakeoverUndone { WentBack, retry: true, person: false,
        cause: "The new server couldn't take its place, so the server from before is running again. Its folder and data are as they were.", fix: None }
    NothingTakenOver { NotReadyForIt, retry: false, person: false,
        cause: "This installation didn't take the place of another server, so there is none to give back to.", fix: Some("wordperch status") }
    GiveBackUndone { WentBack, retry: true, person: false,
        cause: "The server from before didn't become ready, so the new one is running again with its data.", fix: Some("wordperch doctor") }
    SettingRefused { NotRunning, retry: false, person: false,
        cause: "Each line of settings.env is a WORDPERCH_ setting, an equals sign and its value. WordPerch sets its own folders and port. Correct the line, then start the server.", fix: Some("wordperch start") }
    ChangeUnfinished { Busy, retry: true, person: false,
        cause: "An install, update or rollback stopped before its end, for example because the power went out. WordPerch can finish or undo it.", fix: Some("wordperch doctor --fix") }
    ProgramDamaged { NotReadyForIt, retry: false, person: false,
        cause: "Files of the installed version are missing or changed. Your books and data are apart from them, and installing the same bundle again keeps them.", fix: Some("wordperch uninstall && tar -xf <bundle> wordperch && ./wordperch install --file <bundle>") }
    ServiceMissing { NotRunning, retry: true, person: false,
        cause: "The service that runs the server was removed, changed or turned off.", fix: Some("wordperch doctor --fix") }
    ServerStopped { NotRunning, retry: true, person: false,
        cause: "Someone stopped the server, or nobody has started it yet.", fix: Some("wordperch start") }
    NotWithComputer { NotReadyForIt, retry: true, person: true,
        cause: "WordPerch starts when you sign in, not with the computer. An administrator has to allow more.", fix: Some("sudo loginctl enable-linger \"$USER\"") }
    DiskFull { NotReadyForIt, retry: true, person: true,
        cause: "When it fills up, WordPerch can't save reading places or backups. Free some space on the server.", fix: None }
    DatabaseDamaged { NotRunning, retry: false, person: true,
        cause: "A failing disk or a power cut can damage the database file. Returning to a backup loses what was written since, so a person has to decide.", fix: None }
    DatabaseNewer { NotRunning, retry: false, person: false,
        cause: "A newer WordPerch used this data last. Install that version, or a newer one.", fix: Some("wordperch update --file <bundle>") }
    DatabaseUnreadable { NotRunning, retry: true, person: false,
        cause: "The database file can't be opened. It and its folder must belong to the person who runs WordPerch.", fix: None }
    KeyLost { NotRunning, retry: false, person: true,
        cause: "Saved sign-ins and connections are locked with this key, so WordPerch won't make a new one. Its own backups hold a copy. Without one there, put back the copy you kept.", fix: Some("wordperch doctor --fix") }
    KeyRefused { NotRunning, retry: true, person: false,
        cause: "The key must be a plain file that only its owner can read and write, and hold a WordPerch key.", fix: Some("wordperch doctor --fix") }
    KeyWrong { NotRunning, retry: false, person: true,
        cause: "The key file belongs to another server or an older copy, so saved sign-ins and connections stay locked. Put this server's own key back.", fix: None }
    OwnerMissing { NotReadyForIt, retry: true, person: true,
        cause: "Nobody owns this server yet, so nobody can sign in. The command gives a link that a person has to open.", fix: Some("wordperch connect") }
    AddressNotSecure { NotReadyForIt, retry: true, person: true,
        cause: "The phone app needs an address that starts with https. WordPerch can make one with your own Tailscale account, or use one you already have, such as a reverse proxy's.", fix: Some("wordperch setup") }
    AddressUnknown { NotRunning, retry: true, person: true,
        cause: "The name in the server's address doesn't lead anywhere. Check its DNS record and WORDPERCH_PUBLIC_ORIGIN in settings.env.", fix: None }
    AddressClosed { NotRunning, retry: true, person: true,
        cause: "Nothing listens at the server's own address. Check that the reverse proxy is running and leads to this server's port.", fix: None }
    AddressSilent { NotRunning, retry: true, person: true,
        cause: "The server's own address didn't answer from this computer. Some routers don't let a computer reach its own public address, so try it from a phone first. If that fails too, check the router and the reverse proxy.", fix: None }
    AddressElsewhere { NotRunning, retry: true, person: true,
        cause: "Something other than this server answers at its address. Check where the reverse proxy leads.", fix: None }
    CertificateRefused { NotRunning, retry: true, person: true,
        cause: "Apps and browsers refuse a certificate that is out of date or made for another name. Renew or replace it in the reverse proxy.", fix: None }
    CertificateUntrusted { NotReadyForIt, retry: true, person: true,
        cause: "Phones and browsers refuse it unless each of them trusts that issuer. Install the issuer's certificate on every device, or use a publicly trusted one in the reverse proxy.", fix: None }
    AddressExists { NotReadyForIt, retry: false, person: true,
        cause: "WordPerch never replaces an address that someone set up. To use Tailscale instead, remove WORDPERCH_PUBLIC_ORIGIN from settings.env first. Phones that use the old address then have to be connected again.", fix: None }
    AddressNotOffered { NotReadyForIt, retry: false, person: false,
        cause: "This version of WordPerch, or the way it was installed, comes without the part that makes a secure address.", fix: None }
    AddressNotKept { NotReadyForIt, retry: true, person: false,
        cause: "The server couldn't save the change in its address folder. Check that the disk has room and that the folder belongs to the person who runs WordPerch.", fix: Some("wordperch doctor") }
    AddressMakerStopped { NotRunning, retry: true, person: false,
        cause: "The part of WordPerch that holds the secure address isn't running. The server still works on this computer.", fix: Some("wordperch start") }
    TailscaleUnreachable { NotRunning, retry: true, person: false,
        cause: "Tailscale didn't answer. Check this computer's internet connection. WordPerch keeps trying, and the server still works on this computer.", fix: None }
    TailscaleSignInEnds { NotReadyForIt, retry: true, person: true,
        cause: "Tailscale asks for a new sign-in from time to time. Sign in again before that day, and nothing stops working. You can also turn off key expiry for this server on Tailscale's Machines page.", fix: Some("wordperch setup") }
    TailscaleSignInEnded { NotRunning, retry: true, person: true,
        cause: "Tailscale wants a person to sign in again. Until then only this computer reaches the server.", fix: Some("wordperch setup") }
    TailscaleRemoved { NotRunning, retry: true, person: true,
        cause: "Someone removed this server from the Tailscale account. Sign in again to put it back.", fix: Some("wordperch setup") }
    CertificateLimited { NotReadyForIt, retry: true, person: false,
        cause: "Let's Encrypt gives each name only a few certificates a week, and this one has had them. WordPerch tries again later.", fix: None }
    CertificateNotMade { NotReadyForIt, retry: true, person: false,
        cause: "Let's Encrypt didn't give this server a certificate. WordPerch tries again. If it keeps failing, check that HTTPS is still on for the Tailscale account.", fix: None }
    AddressNotFound { NotRunning, retry: true, person: true,
        cause: "The new address doesn't lead anywhere yet. That can take a few minutes. If it lasts, check that MagicDNS is on in the Tailscale account.", fix: None }
    LibraryMissing { NotReadyForIt, retry: true, person: true,
        cause: "No library is connected, so there is nothing to read yet. A person connects one in the app.", fix: None }
    LibrarySilent { NotReadyForIt, retry: true, person: true,
        cause: "Readers can't open books they haven't downloaded. Check that the library is running.", fix: None }
    SandboxNotReady { NotReadyForIt, retry: true, person: true,
        cause: "Only the AI programs need this. They run in Podman 4.9 or newer, which an administrator installs with the computer's package manager. Everything else works without it.", fix: None }
    ApprovalWaiting { NotReadyForIt, retry: true, person: true,
        cause: "It stays off until you look at what it asks for.", fix: None }
    PluginFailed { NotReadyForIt, retry: true, person: true,
        cause: "The plugin stopped working or its file is damaged. The Plugins page says why, and can update, turn off or remove it.", fix: None }
    BackupFailed { NotReadyForIt, retry: true, person: false,
        cause: "New notes and reading places aren't backed up yet. Open Backups to try again.", fix: Some("wordperch backup now") }
    BackupMissing { NotReadyForIt, retry: true, person: false,
        cause: "New notes and reading places aren't backed up. Open Backups and choose Back up now.", fix: Some("wordperch backup now") }
    CopyFailed { NotReadyForIt, retry: true, person: true,
        cause: "The backups on the server are fine, but the storage you chose doesn't get them. Open Backups to see why.", fix: None }
    CopyGone { NotReadyForIt, retry: true, person: true,
        cause: "WordPerch sent a new one. If you didn't delete it yourself, check who else can use that storage.", fix: None }
    ServerUpdate { NotReadyForIt, retry: true, person: false,
        cause: "Open Your server to see what's new and how to update.", fix: Some("wordperch update --file <bundle>") }
    ServerCheckFailed { NotRunning, retry: true, person: false,
        cause: "The installed version couldn't look at its own settings and data, or is older than this check.", fix: Some("journalctl --user -u wordperch.service -n 50") }
    BooksRefused { NotReadyForIt, retry: false, person: false,
        cause: "Name a folder that you can read and that is apart from WordPerch's own. WordPerch only reads it.", fix: Some("wordperch setup --books <folder>") }
    AddressRefused { Arguments, retry: false, person: false,
        cause: "It must start with https:// and hold only a name and perhaps a port, such as https://books.example.com.", fix: Some("wordperch setup --address <https address>") }
    AgentNotConnected { NotReadyForIt, retry: false, person: true,
        cause: "An admin of that server has to approve this agent first, in the app.", fix: Some("wordperch agent connect <https address>") }
    AgentUnanswered { NotReadyForIt, retry: true, person: true,
        cause: "Nobody approved the agent within ten minutes, so the link stopped working. Ask for a new one when the admin is there.", fix: Some("wordperch agent connect <https address>") }
    AgentRefused { NotReadyForIt, retry: false, person: true,
        cause: "An admin turned the agent away. Talk to them before you ask again.", fix: None }
    AgentAccessEnded { NotReadyForIt, retry: false, person: true,
        cause: "Its time is over, or an admin removed it. An admin has to approve the agent again.", fix: Some("wordperch agent connect <https address>") }
    AgentCallRefused { NotReadyForIt, retry: false, person: false,
        cause: "The server refused the request or couldn't do it. An agent can manage the server, but never opens anyone's notes, chats or books.", fix: None }
    EntryMissing { Arguments, retry: false, person: false,
        cause: "The server's records have no problem with that number. They are kept for a limited time.", fix: Some("wordperch logs") }
    RecordUnreadable { Unexpected, retry: false, person: true,
        cause: "The installation's own records are damaged or were made by a newer manager.", fix: None }
    Failed { Unexpected, retry: true, person: false,
        cause: "Something on this computer refused a step WordPerch needs.", fix: None }
}

impl From<Trouble> for Code {
    fn from(trouble: Trouble) -> Self {
        match trouble {
            Trouble::ServiceUnreachable => Self::TailscaleUnreachable,
            Trouble::SignInEnded => Self::TailscaleSignInEnded,
            Trouble::DeviceRemoved => Self::TailscaleRemoved,
            Trouble::CertificateLimited => Self::CertificateLimited,
            Trouble::CertificateFailed => Self::CertificateNotMade,
            Trouble::NameNotFound => Self::AddressNotFound,
            Trouble::ProgramStopped => Self::AddressMakerStopped,
            Trouble::NotKept => Self::AddressNotKept,
        }
    }
}

impl From<Refusal> for Code {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Unavailable => Self::AddressNotOffered,
            Refusal::AddressExists => Self::AddressExists,
            Refusal::NotKept => Self::AddressNotKept,
        }
    }
}

impl Code {
    pub fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|name| name.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|code| code.name() == name)
    }
}

pub fn catalogue() -> String {
    let mut out = String::from(HEAD);
    for code in Code::ALL {
        let yes = |set: bool| if set { "Yes" } else { "No" };
        let fix = code.fix().map_or_else(String::new, |fix| format!("`{fix}`"));
        let row = [
            format!("`{}`", code.name()),
            code.cause().to_owned(),
            fix,
            yes(code.safe_to_retry()).to_owned(),
            yes(code.needs_person()).to_owned(),
            code.exit().status().to_string(),
        ];
        out.push_str("| ");
        out.push_str(&row.map(|cell| cell.replace('|', "\\|")).join(" | "));
        out.push_str(" |\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_explains_itself_in_whole_sentences() {
        for code in Code::ALL {
            assert!(code.cause().ends_with('.'), "{code:?}");
            assert!(code.cause().len() > 20, "{code:?}");
            assert!(code.fix().is_none_or(|fix| !fix.trim().is_empty()), "{code:?}");
            assert!((1..=8).contains(&code.exit().status()), "{code:?}");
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

    #[test]
    fn a_code_reads_back_from_its_name_and_the_page_has_every_one() {
        let page = catalogue();
        for code in Code::ALL {
            assert_eq!(Code::parse(&code.name()), Some(*code));
            assert!(page.contains(&format!("| `{}` | {}", code.name(), code.cause())));
        }
        assert_eq!(Code::parse("nothing"), None);
    }

    #[test]
    fn whoever_reads_an_entry_can_act_on_it() {
        for code in Code::ALL.iter().filter(|code| code.exit() == Exit::NotRunning) {
            assert!(
                code.fix().is_some() || code.needs_person() || code.cause().matches('.').count() > 1,
                "{code:?}"
            );
        }
    }
}
