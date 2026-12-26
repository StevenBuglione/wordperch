use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use wordperch_manager_api::Problem;

use super::old::{Old, refused};
use crate::settings::{MANAGED, parse};
use crate::{Place, failed};

const READ: &str = r#"set -eu
cd "$1"
. ./server.env
if [ -f "agents/$2.env" ]; then . "./agents/$2.env"; fi
exec env -0"#;
const SHELLS_OWN: [&str; 7] = ["HOME", "PATH", "PWD", "OLDPWD", "SHLVL", "_", "SHELL"];
const SET_BY_START: &str = "WORDPERCH_BIND_ADDRESS";
const NIGHTLY: &str = "WORDPERCH_NIGHTLY_BACKUPS";
const BACKUPS: &str = "WORDPERCH_BACKUP_DIR";
const LARGEST: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Default)]
pub(crate) struct Carried {
    pub(crate) settings: Vec<(String, String)>,
    pub(crate) programs: Vec<(PathBuf, PathBuf)>,
    pub(crate) left: Vec<String>,
    pub(crate) bytes: u64,
}

impl Carried {
    fn value(&self, name: &str) -> Option<&str> {
        let found = self.settings.iter().rev().find(|(held, _)| held == name);
        found.map(|(_, value)| value.as_str()).filter(|value| !value.is_empty())
    }

    pub(crate) fn origin(&self) -> Option<String> {
        let origin = self.value("WORDPERCH_PUBLIC_ORIGIN")?.trim_end_matches('/');
        Some(format!(
            "{origin}{}",
            self.value("WORDPERCH_BASE_PATH").unwrap_or_default()
        ))
    }

    pub(crate) fn text(&self) -> String {
        let lines = self
            .settings
            .iter()
            .map(|(name, value)| format!("{name}=\"{value}\"\n"));
        lines.collect()
    }

    pub(crate) fn names(&self) -> Vec<&str> {
        self.settings.iter().map(|(name, _)| name.as_str()).collect()
    }
}

fn exported(old: &Old) -> Result<Vec<(String, String)>, Problem> {
    let output = crate::host::read_settings(READ, &old.folder, old.release.build)
        .map_err(|error| failed("read the old server's settings", &error))?;
    if !output.status.success() {
        return Err(refused("The old server's settings can't be read."));
    }
    let text = String::from_utf8(output.stdout).map_err(|_| refused("The old server's settings aren't plain text."))?;
    let pairs = text.split('\0').filter_map(|pair| pair.split_once('='));
    Ok(pairs.map(|(name, value)| (name.to_owned(), value.to_owned())).collect())
}

pub(crate) fn carried(old: &Old, place: &Place) -> Result<Carried, Problem> {
    let mut carried = Carried::default();
    for (name, value) in exported(old)? {
        if SHELLS_OWN.contains(&name.as_str()) || MANAGED.contains(&name.as_str()) || name == SET_BY_START {
            continue;
        }
        let elsewhere = name == BACKUPS && !Path::new(&value).starts_with(old.data());
        if !name.starts_with("WORDPERCH_") || name == NIGHTLY || elsewhere {
            carried.left.push(name);
            continue;
        }
        let value = moved(&name, value, old, place, &mut carried)?;
        carried.settings.push((name, value));
    }
    carried.settings.sort();
    carried.left.sort();
    if parse(&carried.text()).ok().as_ref() != Some(&carried.settings) {
        let odd: BTreeSet<&str> = carried
            .settings
            .iter()
            .filter(|(name, value)| parse(&format!("{name}=\"{value}\"")) != Ok(vec![(name.clone(), value.clone())]))
            .map(|(name, _)| name.as_str())
            .collect();
        let names = odd.into_iter().collect::<Vec<_>>().join(", ");
        return Err(refused(format!(
            "These settings can't be carried over as one line each: {names}."
        )));
    }
    Ok(carried)
}

fn moved(name: &str, value: String, old: &Old, place: &Place, carried: &mut Carried) -> Result<String, Problem> {
    let path = Path::new(&value);
    if let Ok(inside) = path.strip_prefix(old.data()) {
        return Ok(place.data().join(inside).display().to_string());
    }
    if !path.starts_with(&old.folder) && !path.starts_with("/nix/store") {
        return Ok(value);
    }
    let missing = || refused(format!("{name} names something that isn't there."));
    let real = std::fs::canonicalize(path).map_err(|_| missing())?;
    let bytes = super::mirror::size(&real).map_err(|_| missing())?;
    carried.bytes = carried.bytes.saturating_add(bytes);
    if carried.bytes > LARGEST {
        return Err(refused(format!("{name} names a folder that is too large to copy.")));
    }
    let own = name.trim_start_matches("WORDPERCH_").to_ascii_lowercase();
    let target = place
        .root()
        .join(super::mirror::PROGRAMS)
        .join(own)
        .join(path.file_name().ok_or_else(missing)?);
    let shown = target.display().to_string();
    carried.programs.push((real, target));
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use wordperch_manager_api::Release;

    use super::*;

    fn old(folder: &Path) -> Old {
        Old {
            folder: folder.to_owned(),
            port: 18790,
            release: Release {
                name: "household-7".to_owned(),
                version: "0.1.0".to_owned(),
                build: 7,
                commit: String::new(),
                local_build: true,
            },
            reached: false,
            timer: false,
        }
    }

    #[test]
    fn settings_come_along_and_their_programs_with_them() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("old");
        fs::create_dir_all(folder.join("agents/claude/abc")).unwrap();
        fs::write(folder.join("agents/claude/abc/claude"), "program").unwrap();
        fs::write(
            folder.join("server.env"),
            "export WORDPERCH_PUBLIC_ORIGIN='https://books.example.com/'\nexport WORDPERCH_NIGHTLY_BACKUPS=off
             export WORDPERCH_MUSIC_DIR=\"$PWD/data/music\" OTHER=1\nWORDPERCH_NOT_EXPORTED=1\n",
        )
        .unwrap();
        fs::write(
            folder.join("agents/7.env"),
            "export WORDPERCH_CLAUDE_PROGRAM=\"$PWD/agents/claude/abc/claude\"\n",
        )
        .unwrap();
        let place = Place::at(&home.path().join("new")).unwrap();
        let carried = carried(&old(&folder), &place).unwrap();
        assert_eq!(
            carried.names(),
            [
                "WORDPERCH_CLAUDE_PROGRAM",
                "WORDPERCH_MUSIC_DIR",
                "WORDPERCH_PUBLIC_ORIGIN"
            ]
        );
        assert_eq!(carried.left, ["OTHER", "WORDPERCH_NIGHTLY_BACKUPS"]);
        let copy = place.data().join("programs/claude_program/claude");
        assert_eq!(carried.value("WORDPERCH_CLAUDE_PROGRAM"), copy.to_str());
        assert_eq!(
            carried.value("WORDPERCH_MUSIC_DIR"),
            place.data().join("music").to_str()
        );
        assert_eq!(carried.origin().unwrap(), "https://books.example.com");
        assert_eq!((carried.programs.len(), carried.bytes), (1, 7));
    }

    #[test]
    fn a_setting_that_cannot_be_kept_is_named_but_never_shown() {
        let home = tempfile::tempdir().unwrap();
        fs::write(
            home.path().join("server.env"),
            "export WORDPERCH_LOG='one\ntwo secret'\n",
        )
        .unwrap();
        let place = Place::at(&home.path().join("new")).unwrap();
        let problem = carried(&old(home.path()), &place).unwrap_err();
        assert!(problem.message.contains("WORDPERCH_LOG"), "{problem}");
        assert!(!problem.message.contains("secret"), "{problem}");
    }
}
