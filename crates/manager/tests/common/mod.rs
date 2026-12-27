#![allow(dead_code, reason = "each test file uses its own part of the stand-in computer")]

mod home;
pub(crate) mod old;
pub(crate) mod page;
pub(crate) mod person;
pub(crate) mod tailnet;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use wordperch_address_api::program::{Said, Told};
use wordperch_address_api::{KEPT_FILE, Kept};
use wordperch_manager::{
    ADDRESS_SERVICE, ADDRESS_WATCH, Expected, Host, Installer, OLD_SERVICE, OLD_TIMER, Outside, Place, REQUEST_SERVICE,
    REQUEST_WATCH, Reach, Run, SERVICE, UPDATER,
};
use wordperch_manager_api::{Bundle, Check, Code, Finding, LibraryState, Problem, Service, Step, Trust};
use wordperch_store::replace::Access;
use wordperch_store::snapshot::{self, Sources};
use wordperch_store::{DATABASE_FILE, Migrator, Store, migrations};
use wordperch_testkit::registry::Registry;

pub(crate) const SEED: &str = "
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('ada', 'source', 1, 'Ada', x'01', 1), ('bo', 'source', 2, 'Bo', x'02', 1);
INSERT INTO library_series(id) VALUES('book-lantern');
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('edition', 'book-lantern',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855', 'v1');
INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at) VALUES
    ('ada', 'edition', 'c1.xhtml', 40, 1, 1772366300);
INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'0A0A', 'ada', 4102444800);
";

const RECORDED: &str = r#"{"entries":[{"number":7,"message":"A backup failed: the disk is full","severity":"error","times":2,"first":1,"last":9,"fromDevice":false,"more":null}]}"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Fault {
    None,
    NeverStarts,
    StopsOnTheRealData,
    NeverReady,
    CannotHelp,
    LosesPlaces,
    CannotAddWrites,
    CannotReturnWrites,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Build {
    pub(crate) number: u32,
    pub(crate) newest: usize,
    pub(crate) fault: Fault,
}

pub(crate) fn build(number: u32) -> Build {
    Build {
        number,
        newest: migrations().len() - 1,
        fault: Fault::None,
    }
}

impl Build {
    pub(crate) fn upgrading(self) -> Self {
        Self {
            newest: migrations().len(),
            ..self
        }
    }

    pub(crate) fn news(&self) -> Vec<String> {
        vec![format!("Build {} finds words faster.", self.number)]
    }

    pub(crate) fn with(self, fault: Fault) -> Self {
        Self { fault, ..self }
    }
}

#[derive(Debug, Default)]
struct State {
    units: BTreeMap<String, Service>,
    enabled: BTreeSet<String>,
    reads_at: Option<(Step, String)>,
    old_breaks: bool,
    wont_run: Option<&'static str>,
    lingering: bool,
    root: bool,
    space: Option<u64>,
    crash: Option<(Step, String)>,
    points: Vec<(Step, String)>,
    broken: Vec<u32>,
    commands: Vec<String>,
    codes: u32,
    owner: Option<&'static str>,
    reach: Option<Reach>,
    taken: Vec<u16>,
    failed_backups: u32,
    still_starting: u32,
    stops: u32,
    visit: person::Visit,
    tailnet: tailnet::Tailnet,
}

#[derive(Debug, Clone)]
pub(crate) struct Computer {
    state: Arc<Mutex<State>>,
    home: PathBuf,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PowerCut;

pub(crate) struct Home {
    pub(crate) folder: tempfile::TempDir,
    pub(crate) computer: Computer,
    pub(crate) keys: Registry,
}

fn value(run: &Run, name: &str) -> PathBuf {
    let found = run.environment.iter().rev().find(|(held, _)| held == name);
    found.map(|(_, value)| PathBuf::from(value)).unwrap()
}

fn build_of(run: &Run) -> Build {
    let release = run.program.parent().unwrap().parent().unwrap();
    serde_json::from_slice(&fs::read(release.join("share/build.json")).unwrap()).unwrap()
}

static OLDER: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let folder = tempfile::tempdir().unwrap();
    let older = &migrations()[..migrations().len() - 1];
    Migrator::new(folder.path(), folder.path())
        .migrations(older)
        .run()
        .unwrap();
    let file = folder.path().join(DATABASE_FILE);
    let mode = Connection::open(&file).unwrap();
    mode.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(())).unwrap();
    drop(mode);
    fs::read(file).unwrap()
});

fn open_data(build: &Build, state: &Path, assets: &Path) -> Result<(), String> {
    let has_what_older_holds = build.newest >= migrations().len() - 1;
    if has_what_older_holds && !state.join(DATABASE_FILE).exists() {
        fs::write(state.join(DATABASE_FILE), &*OLDER).unwrap();
    }
    Migrator::new(state, assets)
        .migrations(&migrations()[..build.newest])
        .run()
        .map(drop)
        .map_err(|error| error.to_string())
}

fn lose_places(state: &Path) {
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    db.execute("DELETE FROM reading_checkpoint", []).unwrap();
}

impl Computer {
    fn inner(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, unit: &str, service: Service) {
        self.inner().units.insert(unit.to_owned(), service);
    }

    fn installer(&self) -> Installer<Self> {
        let place = Place::at(&self.home.join("wordperch")).unwrap();
        let outside = Outside {
            units: self.home.join("units"),
            commands: self.home.join("bin"),
        };
        Installer::new(place, outside, self.clone())
    }

    fn serve(&self) -> Option<Service> {
        let Ok(Some(run)) = self.installer().serving() else {
            return None;
        };
        let build = build_of(&run);
        let broken = self.inner().broken.contains(&build.number);
        let (state, assets) = (value(&run, "WORDPERCH_STATE_DIR"), value(&run, "WORDPERCH_ASSETS_DIR"));
        if broken || build.fault == Fault::NeverStarts || open_data(&build, &state, &assets).is_err() {
            return Some(Service::Failed);
        }
        if build.fault == Fault::StopsOnTheRealData {
            return Some(Service::Failed);
        }
        Some(Service::Running)
    }

    fn link(&self, run: &Run) -> String {
        assert_eq!(value(run, "WORDPERCH_MANAGED"), Path::new("1"));
        let public = run
            .environment
            .iter()
            .rev()
            .find(|(name, _)| name == "WORDPERCH_PUBLIC_ORIGIN");
        let made = run
            .environment
            .iter()
            .find(|(name, _)| name == "WORDPERCH_ADDRESS_DIR")
            .and_then(|(_, folder)| fs::read_to_string(Path::new(folder).join(KEPT_FILE)).ok())
            .and_then(|text| Kept::read(&text)?.in_use().map(str::to_owned));
        let origin = public
            .map(|(_, set)| set.to_string_lossy().into_owned())
            .or(made)
            .unwrap_or_else(|| "http://localhost:8785".to_owned());
        let mut state = self.inner();
        state.codes += 1;
        state.visit.is_given_a_code();
        let answer = if state.owner.is_some() {
            serde_json::json!({ "link": format!("{origin}/reader/"), "needsOwner": false, "expiresAt": null })
        } else {
            let link = format!("{origin}/reader/#/setup?code=code-{}", state.codes);
            serde_json::json!({ "link": link, "needsOwner": true, "expiresAt": 900 })
        };
        answer.to_string()
    }

    fn check(&self, run: &Run) -> String {
        let key = value(run, "WORDPERCH_KEY_FILE");
        let held = fs::read(&key);
        let private = fs::metadata(&key).is_ok_and(|found| found.permissions().mode() & 0o777 == 0o600);
        let key = match held {
            Err(_) => Finding::broken(Check::Key, Problem::new(Code::KeyLost, "The key is missing.")),
            Ok(_) if !private => Finding::broken(Check::Key, Problem::new(Code::KeyRefused, "The key is open.")),
            Ok(held) if held != b"key" => {
                Finding::broken(Check::Key, Problem::new(Code::KeyWrong, "The key doesn't fit."))
            }
            Ok(_) => Finding::good(Check::Key, "The key fits."),
        };
        let backups = if self.inner().failed_backups > 0 {
            Finding::broken(
                Check::Backups,
                Problem::new(Code::BackupFailed, "The last backup didn't finish."),
            )
        } else {
            Finding::good(Check::Backups, "Backups are up to date.")
        };
        serde_json::to_string(&[key, backups]).unwrap()
    }

    fn run_updater(&self) {
        self.set(UPDATER, Service::Running);
        for _ in 0..10 {
            if self.installer().resume().is_ok() {
                break;
            }
        }
        self.set(UPDATER, Service::Stopped);
    }
}

impl Host for Computer {
    fn is_root(&self) -> bool {
        self.inner().root
    }

    fn check_services(&self) -> Result<(), Problem> {
        Ok(())
    }

    fn reload(&self) -> Result<(), Problem> {
        Ok(())
    }

    fn enable(&self, unit: &str) -> Result<(), Problem> {
        self.inner().enabled.insert(unit.to_owned());
        Ok(())
    }

    fn disable(&self, unit: &str) -> Result<(), Problem> {
        self.inner().enabled.remove(unit);
        Ok(())
    }

    fn start(&self, unit: &str) -> Result<(), Problem> {
        if unit == UPDATER {
            self.run_updater();
        } else if unit == OLD_SERVICE {
            self.start_old();
        } else if [
            OLD_TIMER,
            ADDRESS_SERVICE,
            ADDRESS_WATCH,
            REQUEST_SERVICE,
            REQUEST_WATCH,
        ]
        .contains(&unit)
        {
            self.set(unit, Service::Running);
        } else if self.state(unit) != Service::Running
            && let Some(service) = self.serve()
        {
            if service == Service::Running {
                assert_ne!(self.state(OLD_SERVICE), Service::Running, "two servers at once");
            }
            self.set(unit, service);
        }
        Ok(())
    }

    fn stop(&self, unit: &str) -> Result<(), Problem> {
        self.inner().stops += 1;
        self.set(unit, Service::Stopped);
        Ok(())
    }

    fn state(&self, unit: &str) -> Service {
        if !self.home.join("units").join(unit).exists() {
            return Service::Missing;
        }
        self.inner().units.get(unit).copied().unwrap_or(Service::Stopped)
    }

    fn is_enabled(&self, unit: &str) -> bool {
        self.inner().enabled.contains(unit)
    }

    fn starts_with_computer(&self) -> bool {
        self.inner().lingering
    }

    fn start_with_computer(&self) -> bool {
        self.inner().lingering = true;
        true
    }

    fn server(&self, run: &Run) -> Result<String, String> {
        if run.args.last().is_some_and(|word| word == "renew-services") {
            let renewed = self.installer().renew_services();
            return renewed.map(|()| String::new()).map_err(|problem| problem.message);
        }
        let build = build_of(run);
        let words: Vec<String> = run
            .args
            .iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        self.inner()
            .commands
            .push(format!("{}: {}", build.number, words[..2].join(" ")));
        let said = |error: &dyn std::fmt::Display| error.to_string();
        if build.fault == Fault::CannotHelp && !run.apart && words != ["admin", "init-key"] {
            return Err("it stopped with an error".to_owned());
        }
        let state = value(run, "WORDPERCH_STATE_DIR");
        let assets = value(run, "WORDPERCH_ASSETS_DIR");
        match words.as_slice() {
            ["admin", "init-key"] => {
                let key = value(run, "WORDPERCH_KEY_FILE");
                fs::write(&key, "key")
                    .and_then(|()| fs::set_permissions(&key, fs::Permissions::from_mode(0o600)))
                    .map_err(|error| said(&error))
            }
            ["admin", "link"] => return Ok(self.link(run)),
            ["admin", "setup"] => return Ok(self.setup_facts()),
            ["admin", "books", folder] => return Ok(self.add_books(folder)),
            ["admin", "books-later"] => {
                self.inner().visit.library = Some(LibraryState::Later);
                Ok(())
            }
            ["admin", "check"] => return Ok(self.check(run)),
            ["admin", "problems"] => return Ok(RECORDED.to_owned()),
            ["admin", "problems", _] => return Ok(r#"{"entries":[]}"#.to_owned()),
            ["backup", "now"] => {
                self.inner().failed_backups = 0;
                Ok(())
            }
            ["backup", rest @ ..] => return backup(build.fault, (&state, &assets), rest),
            other => Err(format!("unknown: {other:?}")),
        }
        .map(|()| String::new())
    }

    fn starts(&self, program: &Path) -> Result<(), String> {
        assert!(program.exists());
        self.inner().wont_run.map_or(Ok(()), |why| Err(why.to_owned()))
    }

    fn served(&self, base: &str) -> Option<(String, i64)> {
        assert_eq!(base, old::BASE);
        (self.state(OLD_SERVICE) == Service::Running).then(|| ("0.1.0".to_owned(), i64::from(old::BUILD)))
    }

    fn trial(&self, run: &Run, expected: &Expected, _: Duration) -> Result<(), String> {
        assert!(run.apart, "a rehearsal never sees this computer's own settings");
        assert!(run.environment.iter().all(|(name, _)| name != "WORDPERCH_ADDRESS_DIR"));
        assert!(run.environment.iter().all(|(name, _)| name != "WORDPERCH_UPDATES_DIR"));
        let build = build_of(run);
        assert_eq!(expected.build, build.number);
        let state = value(run, "WORDPERCH_STATE_DIR");
        assert!(state.starts_with(self.home.join("wordperch/work")));
        if build.fault == Fault::NeverStarts {
            return Err("it stopped by itself".to_owned());
        }
        open_data(&build, &state, &value(run, "WORDPERCH_ASSETS_DIR"))?;
        if build.fault == Fault::LosesPlaces {
            lose_places(&state);
        }
        Ok(())
    }

    fn ready(&self, expected: &Expected) -> Result<(), String> {
        let still_starting = self.inner().still_starting;
        if still_starting > 0 {
            self.inner().still_starting = still_starting - 1;
            return Err("it is still starting".to_owned());
        }
        if expected.page.is_none() {
            return self.old_is_ready(expected);
        }
        let place = self.home.join("wordperch");
        let release = fs::read_link(place.join("current")).map_err(|error| error.to_string())?;
        let build: Build =
            serde_json::from_slice(&fs::read(place.join(release).join("share/build.json")).unwrap()).unwrap();
        let running = self.state(SERVICE) == Service::Running;
        if running && build.number == expected.build && build.fault != Fault::NeverReady {
            Ok(())
        } else {
            self.set(SERVICE, Service::Failed);
            Err("it doesn't answer".to_owned())
        }
    }

    fn about_address(&self, folder: &Path, said: &Said) -> io::Result<Told> {
        self.hears(folder, said)
    }

    fn reach(&self, _: &Expected) -> Result<(), Reach> {
        self.inner().reach.map_or(Ok(()), Err)
    }

    fn reads_records(&self, _: &Path, _: &Path) -> bool {
        true
    }

    fn is_port_free(&self, port: u16) -> bool {
        port != 9999 && !self.inner().taken.contains(&port)
    }

    fn free_port(&self) -> io::Result<u16> {
        Ok(4000)
    }

    fn read(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        wordperch_manager::web::read(url, limit)
    }

    fn download(&self, url: &str, sha256: &str, limit: u64, to: &Path) -> Result<(), String> {
        wordperch_manager::web::download(url, sha256, limit, to)
    }

    fn free_space(&self, _: &Path) -> io::Result<u64> {
        Ok(self.inner().space.unwrap_or(u64::MAX))
    }

    fn kavita(&self) -> Option<String> {
        Some("http://127.0.0.1:5000".to_owned())
    }

    fn pause(&self, _: Duration) {
        self.time_passes();
    }

    fn passed(&self, step: Step, point: &'static str) {
        let here = (step, point.to_owned());
        let mut state = self.inner();
        if state.reads_at.as_ref() == Some(&here) {
            state.reads_at = None;
            old::read_on(&self.home, old::LAST_PLACE);
        }
        state.points.push(here.clone());
        if state.crash.as_ref() == Some(&here) {
            state.crash = None;
            drop(state);
            std::panic::resume_unwind(Box::new(PowerCut));
        }
    }
}

pub(crate) fn unsigned(file: &Path) -> Bundle {
    Bundle {
        file: file.to_owned(),
        trust: Trust::Unsigned,
        dry_run: false,
    }
}

pub(crate) fn signed(file: &Path) -> Bundle {
    Bundle {
        trust: Trust::Signed,
        ..unsigned(file)
    }
}

pub(crate) fn crashing<T>(action: impl FnOnce() -> T) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(action)) {
        Ok(value) => Some(value),
        Err(cause) if cause.is::<PowerCut>() => None,
        Err(cause) => std::panic::resume_unwind(cause),
    }
}

fn backup(fault: Fault, (state, assets): (&Path, &Path), words: &[&str]) -> Result<String, String> {
    let said = |error: &dyn std::fmt::Display| error.to_string();
    let returned = |from: &str, target: &str, access: Access| {
        wordperch_store::replace::prepare_return(state, assets, Path::new(from), Path::new(target), access)
            .map_err(|error| said(&error))
    };
    match words {
        ["create" | "before-update", target] => {
            let store = Store::open(state.join(DATABASE_FILE)).map_err(|error| said(&error))?;
            snapshot::write_from(&store, Path::new(target), Sources::default(), &mut |_, _| true, &|| {
                "now".into()
            })
            .map_err(|error| said(&error))?;
        }
        ["export-since", from, target] => {
            wordperch_store::writes::export_since(state, Path::new(from), Path::new(target), &|| "now".into())
                .map_err(|error| said(&error))?;
        }
        ["return-to", from, target] => drop(returned(from, target, Access::AsBackedUp)?),
        ["go-back", from, target, file] => {
            return go_back(
                fault,
                (state, assets),
                Path::new(from),
                Path::new(target),
                Path::new(file),
            );
        }
        ["return-left-out", _] if fault == Fault::CannotReturnWrites => return Err("the disk is full".to_owned()),
        ["return-left-out", kept] => {
            let store = Store::open(state.join(DATABASE_FILE)).map_err(|error| said(&error))?;
            let returned = wordperch_store::writes::return_left_out(&store, Path::new(kept));
            return returned.map(|found| found.to_json()).map_err(|error| said(&error));
        }
        ["hand-back", from, target] => {
            let effects = returned(from, target, Access::AsToday)?;
            return Ok(format!(r#"{{"accessKept":{}}}"#, effects.access_kept));
        }
        other => return Err(format!("unknown: backup {other:?}")),
    }
    Ok(String::new())
}

fn go_back(
    fault: Fault,
    (state, assets): (&Path, &Path),
    from: &Path,
    target: &Path,
    file: &Path,
) -> Result<String, String> {
    let blocked = state.join("no such folder/writes.json");
    let file = if fault == Fault::CannotAddWrites {
        &blocked
    } else {
        file
    };
    let back = wordperch_store::replace::prepare_going_back(state, assets, from, target, file, &|| "now".into())
        .map_err(|error| error.to_string())?;
    let mut said = serde_json::json!({ "tvsSignedOut": back.tvs_signed_out });
    match back.writes {
        Ok(brought) => {
            said["written"] = brought.written.into();
            said["brought"] = brought.brought.into();
            said["leftOut"] = brought.left_out.into();
        }
        Err(error) => said["failed"] = error.to_string().into(),
    }
    Ok(said.to_string())
}
