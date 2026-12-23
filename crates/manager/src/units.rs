use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wordperch_manager_api::{Code, Problem};

use crate::files::{remove_file, write_whole};
use crate::{Host, Installer, Outside, Place, SERVICE, UPDATER, failed};

const MARK: &str = "# Made by WordPerch for ";

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn mark(place: &Place) -> String {
    format!("{MARK}{}", place.shown())
}

pub(crate) fn server(place: &Place) -> String {
    let manager = quoted(&place.manager_program().display().to_string());
    let root = quoted(&place.shown());
    format!(
        "{}
[Unit]
Description=WordPerch
StartLimitIntervalSec=300
StartLimitBurst=5

[Service]
Type=exec
ExecStart={manager} --folder {root} serve
UMask=0077
Restart=on-failure
RestartSec=5
TimeoutStopSec=60
NoNewPrivileges=true

[Install]
WantedBy=default.target
",
        mark(place)
    )
}

pub(crate) fn updater(place: &Place) -> String {
    let manager = quoted(&place.manager_program().display().to_string());
    let root = quoted(&place.shown());
    format!(
        "{}
[Unit]
Description=WordPerch update
StartLimitIntervalSec=600
StartLimitBurst=30

[Service]
Type=exec
ExecStart={manager} --folder {root} resume
UMask=0077
Restart=on-failure
RestartSec=2
TimeoutStopSec=5
NoNewPrivileges=true
",
        mark(place)
    )
}

pub(crate) fn paths(outside: &Outside) -> [PathBuf; 2] {
    [outside.units.join(SERVICE), outside.units.join(UPDATER)]
}

fn is_ours(path: &Path, place: &Place) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
        Ok(found) if found.is_file() => {
            let text = fs::read(path)?;
            Ok(String::from_utf8_lossy(&text).lines().next() == Some(mark(place).as_str()))
        }
        Ok(_) => Ok(false),
    }
}

impl<H: Host> Installer<H> {
    pub(crate) fn check_units(&self) -> Result<(), Problem> {
        for path in paths(&self.outside) {
            let ours = is_ours(&path, &self.place).map_err(|error| failed("look at your services", &error))?;
            if !ours {
                return Err(Problem::new(
                    Code::FolderRefused,
                    format!(
                        "{} already exists, and this installation didn't make it.",
                        path.display()
                    ),
                )
                .because(
                    "Another WordPerch is installed for this user in a different folder. One person has one server.",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn write_units(&self) -> Result<(), Problem> {
        self.check_units()?;
        let mut changed = false;
        fs::create_dir_all(&self.outside.units).map_err(|error| failed("make the services folder", &error))?;
        for (path, text) in paths(&self.outside)
            .iter()
            .zip([server(&self.place), updater(&self.place)])
        {
            if fs::read(path).is_ok_and(|held| held == text.as_bytes()) {
                continue;
            }
            write_whole(path, text.as_bytes(), 0o644).map_err(|error| failed("write its services", &error))?;
            changed = true;
        }
        if changed { self.host.reload() } else { Ok(()) }
    }

    pub(crate) fn remove_units(&self) -> Result<(), Problem> {
        self.check_units()?;
        for path in paths(&self.outside) {
            remove_file(&path).map_err(|error| failed("remove its services", &error))?;
        }
        self.host.reload()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_name_cannot_change_what_the_service_runs() {
        assert_eq!(
            quoted(r#"/home/a b/50%/"x"\$HOME"#),
            r#""/home/a b/50%%/\"x\"\\$$HOME""#
        );
        let place = Place::at(Path::new("/home/ada/my books")).unwrap();
        assert!(server(&place).contains(
            "ExecStart=\"/home/ada/my books/manager/current/wordperch-manager\" --folder \"/home/ada/my books\" serve\n"
        ));
    }

    #[test]
    fn someone_elses_service_is_never_ours() {
        let home = tempfile::tempdir().unwrap();
        let place = Place::at(&home.path().join("wordperch")).unwrap();
        let file = home.path().join("wordperch.service");
        assert!(is_ours(&file, &place).unwrap());
        fs::write(&file, "[Unit]\nDescription=Mine\n").unwrap();
        assert!(!is_ours(&file, &place).unwrap());
        fs::write(&file, server(&Place::at(&home.path().join("other")).unwrap())).unwrap();
        assert!(!is_ours(&file, &place).unwrap());
        fs::write(&file, server(&place)).unwrap();
        assert!(is_ours(&file, &place).unwrap());
    }
}
