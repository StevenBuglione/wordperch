use std::path::Path;
use std::sync::Arc;

use tokio::sync::Notify;
use wordperch_contract::types::ServerInstall;

use super::tv::live::Closing;

const RELEASES: &str = "https://api.github.com/repos/StevenBuglione/wordperch/releases?per_page=20";

#[derive(Debug, Clone, Default)]
pub struct Restart(Arc<Notify>);

impl Restart {
    pub(super) fn ask(&self) {
        self.0.notify_one();
    }

    pub async fn asked(&self) {
        self.0.notified().await;
    }
}

#[derive(Debug, Clone)]
pub struct Upkeep {
    pub nightly_backups: bool,
    pub releases: Option<String>,
    pub outside_sources: bool,
    pub version: String,
    pub install: ServerInstall,
    pub program: Option<&'static str>,
    pub restart: Restart,
    pub closing: Closing,
    pub rehearsal: bool,
}

impl Default for Upkeep {
    fn default() -> Self {
        Self {
            nightly_backups: false,
            releases: None,
            outside_sources: false,
            version: "dev".to_owned(),
            install: ServerInstall::Other,
            program: None,
            restart: Restart::default(),
            closing: Closing::default(),
            rehearsal: false,
        }
    }
}

impl Upkeep {
    pub fn read(raw: &impl Fn(&str) -> Option<String>, version: &str) -> Self {
        let off = |name: &str| raw(name).is_some_and(|value| value.trim().eq_ignore_ascii_case("off"));
        let address = raw("WORDPERCH_UPDATE_URL").filter(|value| !value.trim().is_empty());
        let boxed = boxed(raw);
        Self {
            nightly_backups: !off("WORDPERCH_NIGHTLY_BACKUPS"),
            releases: (!off("WORDPERCH_UPDATE_CHECK")).then(|| address.unwrap_or_else(|| RELEASES.to_owned())),
            outside_sources: !off("WORDPERCH_OUTSIDE_SOURCES"),
            version: version.to_owned(),
            install: installed(boxed, std::env::current_exe().ok().as_deref()),
            program: program(raw, boxed),
            restart: Restart::default(),
            closing: Closing::default(),
            rehearsal: raw("WORDPERCH_REHEARSAL").as_deref() == Some("1"),
        }
    }
}

pub fn command_here(raw: &impl Fn(&str) -> Option<String>, words: &str) -> String {
    format!("{} {words}", program(raw, boxed(raw)).unwrap_or("wordperch"))
}

fn program(raw: &impl Fn(&str) -> Option<String>, boxed: bool) -> Option<&'static str> {
    if raw("WORDPERCH_MANAGED").as_deref() == Some("1") {
        Some("wordperch")
    } else if raw("WORDPERCH_LAUNCHER").as_deref() == Some("start") {
        Some("./start")
    } else {
        boxed.then_some("docker compose exec wordperch wordperch")
    }
}

fn boxed(raw: &impl Fn(&str) -> Option<String>) -> bool {
    raw("container").is_some_and(|value| !value.is_empty())
        || ["/.dockerenv", "/run/.containerenv"]
            .iter()
            .any(|mark| Path::new(mark).exists())
}

fn installed(boxed: bool, program: Option<&Path>) -> ServerInstall {
    if boxed {
        ServerInstall::Container
    } else if program.is_some_and(|program| program.starts_with("/nix/store")) {
        ServerInstall::Nix
    } else {
        ServerInstall::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_install_is_a_container_before_it_is_nix() {
        let nix = Path::new("/nix/store/abc-wordperch/bin/wordperch");
        assert_eq!(installed(true, Some(nix)), ServerInstall::Container);
        assert_eq!(installed(false, Some(nix)), ServerInstall::Nix);
        assert_eq!(
            installed(false, Some(Path::new("/usr/bin/wordperch"))),
            ServerInstall::Other
        );
        assert_eq!(installed(false, None), ServerInstall::Other);
    }

    #[test]
    fn what_started_the_server_decides_the_command_that_reaches_it() {
        let started =
            |name: &'static str, value: &'static str| move |asked: &str| (asked == name).then(|| value.to_owned());
        let managed = started("WORDPERCH_MANAGED", "1");
        assert_eq!(program(&managed, false), Some("wordperch"));
        assert_eq!(command_here(&managed, "admin recover"), "wordperch admin recover");
        let script = started("WORDPERCH_LAUNCHER", "start");
        assert_eq!(command_here(&script, "admin recover"), "./start admin recover");
        assert_eq!(
            command_here(&started("container", "podman"), "admin recover"),
            "docker compose exec wordperch wordperch admin recover"
        );
        assert_eq!(program(&|_| None, false), None, "nothing says how it was installed");
    }

    #[test]
    fn backups_update_checks_and_outside_sources_run_unless_they_are_turned_off() {
        let on = Upkeep::read(&|_| None, "1.0.0");
        assert!(on.nightly_backups && on.outside_sources);
        assert_eq!(on.releases.as_deref(), Some(RELEASES));
        let off = Upkeep::read(
            &|name| name.starts_with("WORDPERCH_").then(|| " Off ".to_owned()),
            "1.0.0",
        );
        assert!(!off.nightly_backups && !off.outside_sources);
        assert_eq!(off.releases, None);
        let moved = Upkeep::read(
            &|name| (name == "WORDPERCH_UPDATE_URL").then(|| "http://127.0.0.1:1/".to_owned()),
            "1.0.0",
        );
        assert_eq!(moved.releases.as_deref(), Some("http://127.0.0.1:1/"));
    }
}
