use std::path::Path;

use crate::discovery::NONE;

const RELEASE: [&str; 2] = ["/etc/os-release", "/usr/lib/os-release"];
const CONTAINED: [&str; 2] = ["/.dockerenv", "/run/.containerenv"];
const RESTART: &str = "wordperch stop && wordperch start";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Getting {
    pub says: String,
    pub command: Option<String>,
}

pub fn here(reason: &str) -> Option<Getting> {
    if CONTAINED.iter().any(|file| Path::new(file).exists()) {
        return None;
    }
    let release = RELEASE.iter().find_map(|file| std::fs::read_to_string(file).ok())?;
    podman(reason, &release)
}

pub fn with(reason: &str, getting: Option<&Getting>) -> String {
    getting.map_or_else(|| reason.to_owned(), |getting| format!("{reason}. {}", getting.says))
}

fn podman(reason: &str, release: &str) -> Option<Getting> {
    let missing = reason == NONE;
    if !missing && !reason.ends_with("or newer") {
        return None;
    }
    if let Some(later) = newer_system(release) {
        let name = value(release, "PRETTY_NAME").unwrap_or("this system");
        let says = format!("The one that comes with {name} is too old. {later} brings one that works");
        return Some(Getting { says, command: None });
    }
    missing.then(|| installs(release))
}

fn installs(release: &str) -> Getting {
    let Some(install) = package_command(release) else {
        return Getting {
            says:
                "An administrator of that computer installs it with the system's package manager, and then WordPerch \
                   has to be restarted"
                    .to_owned(),
            command: None,
        };
    };
    let command = format!("{install} && {RESTART}");
    Getting {
        says: format!("An administrator of that computer installs it with: {command}"),
        command: Some(command),
    }
}

fn newer_system(release: &str) -> Option<&'static str> {
    if matches!(value(release, "UBUNTU_CODENAME"), Some("focal" | "jammy")) {
        return Some("Ubuntu 24.04");
    }
    let version = value(release, "VERSION_ID")?;
    let mut parts = version.split('.').map(str::parse::<u32>);
    let version = (parts.next()?.ok()?, parts.next().and_then(Result::ok).unwrap_or(0));
    match value(release, "ID")? {
        "debian" | "raspbian" if version < (13, 0) => Some("Debian 13"),
        "ubuntu" if version < (24, 4) => Some("Ubuntu 24.04"),
        _ => None,
    }
}

fn package_command(release: &str) -> Option<&'static str> {
    let like = value(release, "ID_LIKE").unwrap_or_default();
    value(release, "ID")
        .into_iter()
        .chain(like.split_whitespace())
        .find_map(|system| match system {
            "debian" | "ubuntu" => Some("sudo apt update && sudo apt install podman"),
            "fedora" | "rhel" | "centos" => Some("sudo dnf install podman"),
            "opensuse" | "suse" => Some("sudo zypper install podman"),
            "arch" => Some("sudo pacman -S podman"),
            _ => None,
        })
}

fn value<'a>(release: &'a str, name: &str) -> Option<&'a str> {
    let found = release
        .lines()
        .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))?;
    let found = found.trim_matches(|c| c == '"' || c == '\'');
    (!found.is_empty()).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::NOT_RUNNING;

    const OLD: &str = "Podman 4.3.1 is too old. WordPerch needs 4.9 or newer";

    fn command(release: &str) -> Option<String> {
        podman(NONE, release).unwrap().command
    }

    #[test]
    fn a_missing_podman_comes_with_the_command_for_the_system() {
        for (release, install) in [
            (
                "ID=ubuntu\nVERSION_ID=\"24.04\"\n",
                "sudo apt update && sudo apt install podman",
            ),
            (
                "PRETTY_NAME=\"Debian 13\"\nID=debian\nVERSION_ID=\"13\"\n",
                "sudo apt update && sudo apt install podman",
            ),
            (
                "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\nVERSION_ID=\"22\"\n",
                "sudo apt update && sudo apt install podman",
            ),
            ("ID=fedora\nVERSION_ID=45\n", "sudo dnf install podman"),
            (
                "ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\nVERSION_ID=\"9.4\"\n",
                "sudo dnf install podman",
            ),
            (
                "ID=\"opensuse-leap\"\nID_LIKE=\"suse opensuse\"\n",
                "sudo zypper install podman",
            ),
            ("ID=arch\n", "sudo pacman -S podman"),
        ] {
            let whole = format!("{install} && wordperch stop && wordperch start");
            assert_eq!(command(release), Some(whole), "{release}");
        }
    }

    #[test]
    fn a_system_whose_own_podman_is_too_old_is_never_told_to_install_it() {
        for (release, later) in [
            (
                "PRETTY_NAME=\"Debian GNU/Linux 12 (bookworm)\"\nID=debian\nVERSION_ID=\"12\"\n",
                "Debian 13",
            ),
            (
                "PRETTY_NAME=\"Ubuntu 22.04.5 LTS\"\nID=ubuntu\nVERSION_ID=\"22.04\"\n",
                "Ubuntu 24.04",
            ),
            (
                "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\nVERSION_ID=\"21.3\"\nUBUNTU_CODENAME=jammy\n",
                "Ubuntu 24.04",
            ),
        ] {
            for reason in [NONE, OLD] {
                let getting = podman(reason, release).unwrap();
                assert_eq!(getting.command, None);
                assert!(
                    getting.says.ends_with(&format!("{later} brings one that works")),
                    "{getting:?}"
                );
            }
        }
    }

    #[test]
    fn an_unknown_system_gets_no_made_up_command() {
        for release in ["ID=nixos\nVERSION_ID=\"26.05\"\n", "", "ID=\n"] {
            let getting = podman(NONE, release).unwrap();
            assert_eq!(getting.command, None);
            assert!(getting.says.contains("package manager"));
        }
    }

    #[test]
    fn other_problems_are_left_as_they_are() {
        let release = "ID=ubuntu\nVERSION_ID=\"24.04\"\n";
        assert_eq!(podman(NOT_RUNNING, release), None);
        assert_eq!(podman(OLD, release), None);
        assert_eq!(with(NOT_RUNNING, None), NOT_RUNNING);
    }
}
