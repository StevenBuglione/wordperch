use std::ffi::OsString;
use std::path::Path;

use wordperch_manager_api::{Code, Problem, Release};

use crate::layout::SERVER_PROGRAM;
use crate::record::Installation;
use crate::{Expected, Host, Installer, Run, failed};

pub(crate) const ADDRESS_FOLDER: &str = "WORDPERCH_ADDRESS_DIR";
pub(crate) const UPDATES_FOLDER: &str = "WORDPERCH_UPDATES_DIR";
pub(crate) const MANAGED: [&str; 14] = [
    "WORDPERCH_STATE_DIR",
    "WORDPERCH_ASSETS_DIR",
    "WORDPERCH_PLUGINS_DIR",
    "WORDPERCH_KEY_FILE",
    "WORDPERCH_WEB_DIR",
    "WORDPERCH_BUILD",
    "WORDPERCH_LOCAL_BUILD",
    "WORDPERCH_MANAGED",
    "WORDPERCH_PORT",
    "WORDPERCH_LOCAL_PORT",
    "WORDPERCH_REHEARSAL",
    "WORDPERCH_PDFIUM_LIBRARY",
    ADDRESS_FOLDER,
    UPDATES_FOLDER,
];
const TRUST_STORES: [&str; 4] = [
    "WORDPERCH_CLAUDE_TRUST_STORE",
    "WORDPERCH_CODEX_TRUST_STORE",
    "WORDPERCH_OPENCODE_TRUST_STORE",
    "WORDPERCH_AGENT_TRUST_STORE",
];
const LISTENING: [&str; 6] = [
    UPDATES_FOLDER,
    ADDRESS_FOLDER,
    "WORDPERCH_BIND_ADDRESS",
    "WORDPERCH_BASE_PATH",
    "WORDPERCH_PUBLIC_ORIGIN",
    "WORDPERCH_UPDATE_CHECK",
];
const PAGES: [&str; 2] = ["sw.js", "index.html"];

type Pairs = Vec<(String, String)>;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Folders<'a> {
    pub(crate) state: &'a Path,
    pub(crate) assets: &'a Path,
    pub(crate) plugins: &'a Path,
    pub(crate) key: &'a Path,
}

pub(crate) fn parse(text: &str) -> Result<Pairs, usize> {
    let mut pairs = Pairs::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let known = |name: &&str| {
            name.strip_prefix("WORDPERCH_").is_some_and(|rest| {
                !rest.is_empty()
                    && rest
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            })
        };
        let (name, value) = line
            .split_once('=')
            .map(|(name, value)| (name.trim_end(), value.trim()))
            .filter(|(name, value)| known(name) && !MANAGED.contains(name) && !value.contains('\0'))
            .ok_or(index + 1)?;
        let bare = [('"', '"'), ('\'', '\'')]
            .iter()
            .find_map(|(open, close)| value.strip_prefix(*open)?.strip_suffix(*close))
            .unwrap_or(value);
        pairs.push((name.to_owned(), bare.to_owned()));
    }
    Ok(pairs)
}

impl<H: Host> Installer<H> {
    pub(crate) fn settings(&self) -> Result<Pairs, Problem> {
        let path = self.place.settings();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Pairs::new()),
            Err(error) => return Err(failed("read settings.env", &error)),
        };
        parse(&text).map_err(|line| {
            Problem::new(
                Code::SettingRefused,
                format!("Line {line} of {} can't be used.", path.display()),
            )
        })
    }

    pub(crate) fn environment(
        &self,
        record: &Installation,
        release: &Release,
        folders: Folders<'_>,
    ) -> Result<Vec<(String, OsString)>, Problem> {
        let mut set: Vec<(String, OsString)> = Vec::new();
        for (name, value) in self.settings()? {
            set.push((name, value.into()));
        }
        let own = self.place.release(&release.name);
        let share = own.join("share/wordperch");
        for name in TRUST_STORES {
            if !set.iter().any(|(held, _)| held == name) {
                set.push((name.to_owned(), share.join("ca-certificates.crt").into()));
            }
        }
        let port = OsString::from(record.port.to_string());
        for (name, value) in [
            ("TZDIR", share.join("zoneinfo").into()),
            ("WORDPERCH_STATE_DIR", folders.state.into()),
            ("WORDPERCH_ASSETS_DIR", folders.assets.into()),
            ("WORDPERCH_PLUGINS_DIR", folders.plugins.into()),
            ("WORDPERCH_KEY_FILE", folders.key.into()),
            ("WORDPERCH_WEB_DIR", own.join("web").into()),
            ("WORDPERCH_BUILD", release.build.to_string().into()),
            ("WORDPERCH_PORT", port.clone()),
            ("WORDPERCH_LOCAL_PORT", port),
            ("WORDPERCH_MANAGED", "1".into()),
            (UPDATES_FOLDER, self.place.updates().into()),
        ] {
            set.push((name.to_owned(), value));
        }
        if self.makes_addresses(release) {
            set.push((ADDRESS_FOLDER.to_owned(), self.place.address().into()));
        }
        if release.local_build {
            set.push(("WORDPERCH_LOCAL_BUILD".to_owned(), "1".into()));
        }
        Ok(set)
    }

    pub(crate) fn server(&self, record: &Installation, release: &Release, args: &[OsString]) -> Result<Run, Problem> {
        let (state, assets) = (self.place.state(), self.place.assets());
        let (plugins, key) = (self.place.plugins(), self.place.key());
        let folders = Folders {
            state: &state,
            assets: &assets,
            plugins: &plugins,
            key: &key,
        };
        Ok(Run {
            program: self.place.release(&release.name).join(SERVER_PROGRAM),
            args: args.to_vec(),
            environment: self.environment(record, release, folders)?,
            apart: false,
        })
    }

    pub(crate) fn rehearsal(
        &self,
        record: &Installation,
        release: &Release,
        port: u16,
        folders: Folders<'_>,
        args: &[OsString],
    ) -> Result<Run, Problem> {
        let mut environment = self.environment(record, release, folders)?;
        environment.retain(|(name, _)| !LISTENING.contains(&name.as_str()));
        for (name, value) in [
            ("WORDPERCH_PORT", port.to_string()),
            ("WORDPERCH_LOCAL_PORT", port.to_string()),
            ("WORDPERCH_REHEARSAL", "1".to_owned()),
            ("WORDPERCH_UPDATE_CHECK", "off".to_owned()),
            ("WORDPERCH_NIGHTLY_BACKUPS", "off".to_owned()),
        ] {
            environment.retain(|(held, _)| held != name);
            environment.push((name.to_owned(), value.into()));
        }
        Ok(Run {
            program: self.place.release(&release.name).join(SERVER_PROGRAM),
            args: args.to_vec(),
            environment,
            apart: true,
        })
    }

    pub(crate) fn expected(&self, release: &Release, base: String) -> Result<Expected, Problem> {
        let manifest = self.manifest(release)?;
        let page = PAGES.iter().find_map(|name| {
            let listed = manifest.listed(&format!("web/{name}"))?;
            Some(((*name).to_owned(), listed.sha256.clone()))
        });
        Ok(Expected {
            base,
            version: release.version.clone(),
            build: release.build,
            page,
        })
    }

    pub(crate) fn local_address(&self, record: &Installation) -> Result<String, Problem> {
        let settings = self.settings()?;
        let set = |name: &str| {
            settings
                .iter()
                .rev()
                .find(|(held, _)| held == name)
                .map(|(_, value)| value.as_str())
                .filter(|value| !value.is_empty())
        };
        let host = match set("WORDPERCH_BIND_ADDRESS") {
            None | Some("0.0.0.0" | "127.0.0.1" | "localhost") => "127.0.0.1".to_owned(),
            Some("::" | "::1" | "[::]" | "[::1]") => "[::1]".to_owned(),
            Some(address) if address.contains(':') && !address.starts_with('[') => format!("[{address}]"),
            Some(address) => address.to_owned(),
        };
        let base = set("WORDPERCH_BASE_PATH").unwrap_or_default();
        Ok(format!("http://{host}:{}{base}", record.port))
    }

    pub(crate) fn own_origin(&self) -> Result<Option<String>, Problem> {
        let set = self.settings()?.into_iter().rev();
        Ok(set
            .filter(|(name, value)| name == "WORDPERCH_PUBLIC_ORIGIN" && !value.is_empty())
            .map(|(_, value)| value.trim_end_matches('/').to_owned())
            .next())
    }

    pub(crate) fn address(&self, record: &Installation) -> Result<String, Problem> {
        let public = self.own_origin()?.or_else(|| self.kept_origin(record));
        let local = self.local_address(record)?;
        let base = local
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('/'))
            .map(|(_, path)| path);
        Ok(match (public, base) {
            (Some(public), Some(base)) => format!("{public}/{base}/reader/"),
            (Some(public), None) => format!("{public}/reader/"),
            (None, _) => format!("{local}/reader/"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_plain_lines() {
        let text = "# mine\n\nWORDPERCH_LOG=debug\nWORDPERCH_KAVITA_URL = \"http://nas.local:5000\"\n";
        assert_eq!(
            parse(text).unwrap(),
            [
                ("WORDPERCH_LOG".to_owned(), "debug".to_owned()),
                ("WORDPERCH_KAVITA_URL".to_owned(), "http://nas.local:5000".to_owned()),
            ]
        );
    }

    #[test]
    fn a_setting_never_moves_the_data_or_reaches_other_programs() {
        for line in [
            "WORDPERCH_STATE_DIR=/tmp",
            "LD_PRELOAD=/tmp/x.so",
            "PATH=/tmp",
            "nothing",
            "WORDPERCH_=1",
        ] {
            assert_eq!(parse(&format!("WORDPERCH_LOG=info\n{line}")), Err(2), "{line}");
        }
    }
}
