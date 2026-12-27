use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wordperch_manager_api::{Code, Problem};

use crate::files::{remove_file, write_whole};
use wordperch_address_api::WANTED_FILE;
use wordperch_updates_api::REQUEST_FILE;

use crate::{
    ADDRESS_PROGRAM, ADDRESS_SERVICE, ADDRESS_WATCH, Host, Installer, Outside, Place, REQUEST_SERVICE, REQUEST_WATCH,
    SERVICE, UPDATER, failed,
};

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
Wants={ADDRESS_WATCH} {REQUEST_WATCH}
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

pub(crate) fn address_holder(place: &Place) -> String {
    let manager = quoted(&place.manager_program().display().to_string());
    let root = quoted(&place.shown());
    format!(
        "{}
[Unit]
Description=WordPerch secure address
PartOf={SERVICE}
After={SERVICE}
StartLimitIntervalSec=600
StartLimitBurst=10

[Service]
Type=exec
ExecStart={manager} --folder {root} hold-address
UMask=0077
Restart=on-failure
RestartSec=10
TimeoutStopSec=20
NoNewPrivileges=true
LockPersonality=true
MemoryDenyWriteExecute=true
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK
RestrictNamespaces=true
RestrictRealtime=true
RestrictSUIDSGID=true
SystemCallArchitectures=native
SystemCallErrorNumber=EPERM
SystemCallFilter=@system-service
",
        mark(place)
    )
}

pub(crate) fn address_watch(place: &Place) -> String {
    let shown = |path: PathBuf| path.display().to_string().replace('%', "%%");
    format!(
        "{}
[Unit]
Description=WordPerch secure address, when someone turns it on
PartOf={SERVICE}
ConditionPathExists={}

[Path]
PathExists={}
Unit={ADDRESS_SERVICE}
",
        mark(place),
        shown(place.current().join(ADDRESS_PROGRAM)),
        shown(place.address().join(WANTED_FILE)),
    )
}

pub(crate) fn request_answerer(place: &Place) -> String {
    let manager = quoted(&place.manager_program().display().to_string());
    let root = quoted(&place.shown());
    format!(
        "{}
[Unit]
Description=WordPerch update, when an admin asks for it in the app
StartLimitIntervalSec=60
StartLimitBurst=20

[Service]
Type=exec
ExecStart={manager} --folder {root} answer-request
UMask=0077
NoNewPrivileges=true
LockPersonality=true
MemoryDenyWriteExecute=true
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK
RestrictNamespaces=true
RestrictRealtime=true
RestrictSUIDSGID=true
",
        mark(place)
    )
}

pub(crate) fn request_watch(place: &Place) -> String {
    let request = place.updates().join(REQUEST_FILE);
    format!(
        "{}
[Unit]
Description=WordPerch requests from the app
PartOf={SERVICE}

[Path]
PathExists={}
Unit={REQUEST_SERVICE}
",
        mark(place),
        request.display().to_string().replace('%', "%%"),
    )
}

pub(crate) fn all(place: &Place, outside: &Outside) -> [(PathBuf, String); 6] {
    [
        (SERVICE, server(place)),
        (UPDATER, updater(place)),
        (ADDRESS_SERVICE, address_holder(place)),
        (ADDRESS_WATCH, address_watch(place)),
        (REQUEST_SERVICE, request_answerer(place)),
        (REQUEST_WATCH, request_watch(place)),
    ]
    .map(|(name, text)| (outside.units.join(name), text))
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
        for (path, _) in all(&self.place, &self.outside) {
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
        for (path, text) in all(&self.place, &self.outside) {
            if fs::read(&path).is_ok_and(|held| held == text.as_bytes()) {
                continue;
            }
            write_whole(&path, text.as_bytes(), 0o644).map_err(|error| failed("write its services", &error))?;
            changed = true;
        }
        if changed { self.host.reload() } else { Ok(()) }
    }

    pub(crate) fn remove_units(&self) -> Result<(), Problem> {
        self.check_units()?;
        for (path, _) in all(&self.place, &self.outside) {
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
