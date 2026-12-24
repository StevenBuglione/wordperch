#![allow(dead_code, reason = "each test file uses its own part of the stand-in computer")]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use wordperch_manager::bundle::{self, Contents, Database, database_versions};
use wordperch_manager::{Expected, Host, Installer, Outside, Place, Run, SERVER_PROGRAM, SERVICE, UPDATER};
use wordperch_manager_api::{Bundle, Install, Manager as _, Problem, Service, Step, Trust};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Fault {
    None,
    NeverStarts,
    StopsOnTheRealData,
    NeverReady,
    CannotHelp,
    LosesPlaces,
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

    pub(crate) fn with(self, fault: Fault) -> Self {
        Self { fault, ..self }
    }
}

#[derive(Debug, Default)]
struct State {
    units: BTreeMap<String, Service>,
    enabled: bool,
    lingering: bool,
    root: bool,
    space: Option<u64>,
    crash: Option<(Step, String)>,
    points: Vec<(Step, String)>,
    broken: Vec<u32>,
    commands: Vec<String>,
    codes: u32,
    owner: Option<&'static str>,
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
    if !state.join(DATABASE_FILE).exists() {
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
        let origin = public.map_or_else(
            || "http://localhost:8785".to_owned(),
            |(_, set)| set.to_string_lossy().into_owned(),
        );
        let mut state = self.inner();
        state.codes += 1;
        let answer = if state.owner.is_some() {
            serde_json::json!({ "link": format!("{origin}/reader/"), "needsOwner": false, "expiresAt": null })
        } else {
            let link = format!("{origin}/reader/#/setup?code=code-{}", state.codes);
            serde_json::json!({ "link": link, "needsOwner": true, "expiresAt": 900 })
        };
        answer.to_string()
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

    fn enable(&self, _: &str) -> Result<(), Problem> {
        self.inner().enabled = true;
        Ok(())
    }

    fn disable(&self, _: &str) -> Result<(), Problem> {
        self.inner().enabled = false;
        Ok(())
    }

    fn start(&self, unit: &str) -> Result<(), Problem> {
        if unit == UPDATER {
            self.run_updater();
        } else if self.state(unit) != Service::Running
            && let Some(service) = self.serve()
        {
            self.set(unit, service);
        }
        Ok(())
    }

    fn stop(&self, unit: &str) -> Result<(), Problem> {
        self.set(unit, Service::Stopped);
        Ok(())
    }

    fn state(&self, unit: &str) -> Service {
        if !self.home.join("units").join(unit).exists() {
            return Service::Missing;
        }
        self.inner().units.get(unit).copied().unwrap_or(Service::Stopped)
    }

    fn starts_with_computer(&self) -> bool {
        self.inner().lingering
    }

    fn start_with_computer(&self) -> bool {
        self.inner().lingering = true;
        true
    }

    fn server(&self, run: &Run) -> Result<String, String> {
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
            ["admin", "init-key"] => fs::write(value(run, "WORDPERCH_KEY_FILE"), "key").map_err(|error| said(&error)),
            ["backup", "create" | "before-update", target] => {
                let store = Store::open(state.join(DATABASE_FILE)).map_err(|error| said(&error))?;
                snapshot::write_from(&store, Path::new(target), Sources::default(), &mut |_, _| true, &|| {
                    "now".into()
                })
                .map(drop)
                .map_err(|error| said(&error))
            }
            ["backup", "export-since", from, target] => {
                wordperch_store::writes::export_since(&state, Path::new(from), Path::new(target), &|| "now".into())
                    .map(drop)
                    .map_err(|error| said(&error))
            }
            ["backup", "return-to", from, target] => {
                wordperch_store::replace::prepare_return(&state, &assets, Path::new(from), Path::new(target))
                    .map(drop)
                    .map_err(|error| said(&error))
            }
            ["admin", "link"] => return Ok(self.link(run)),
            other => Err(format!("unknown: {other:?}")),
        }
        .map(|()| String::new())
    }

    fn trial(&self, run: &Run, expected: &Expected, _: Duration) -> Result<(), String> {
        assert!(run.apart, "a rehearsal never sees this computer's own settings");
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

    fn reads_records(&self, _: &Path, _: &Path) -> bool {
        true
    }

    fn is_port_free(&self, port: u16) -> bool {
        port != 9999
    }

    fn free_port(&self) -> io::Result<u16> {
        Ok(4000)
    }

    fn free_space(&self, _: &Path) -> io::Result<u64> {
        Ok(self.inner().space.unwrap_or(u64::MAX))
    }

    fn pause(&self, _: Duration) {}

    fn passed(&self, step: Step, point: &'static str) {
        let here = (step, point.to_owned());
        let mut state = self.inner();
        state.points.push(here.clone());
        if state.crash.as_ref() == Some(&here) {
            state.crash = None;
            drop(state);
            std::panic::resume_unwind(Box::new(PowerCut));
        }
    }
}

impl Home {
    pub(crate) fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let computer = Computer {
            state: Arc::default(),
            home: folder.path().to_owned(),
        };
        Self {
            folder,
            computer,
            keys: Registry::start(Vec::new()).unwrap(),
        }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub(crate) fn root(&self) -> PathBuf {
        self.path("wordperch")
    }

    pub(crate) fn manager(&self) -> Installer<Computer> {
        self.computer.installer()
    }

    pub(crate) fn bundle(&self, build: &Build) -> PathBuf {
        let tree = self.path(&format!("tree-{}", build.number));
        fs::create_dir_all(tree.join("bin")).unwrap();
        fs::create_dir_all(tree.join("web")).unwrap();
        fs::create_dir_all(tree.join("share")).unwrap();
        fs::write(tree.join(SERVER_PROGRAM), format!("server {}", build.number)).unwrap();
        fs::set_permissions(tree.join(SERVER_PROGRAM), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(tree.join("web/index.html"), format!("reader {}", build.number)).unwrap();
        fs::write(tree.join("share/build.json"), serde_json::to_vec(build).unwrap()).unwrap();
        let manager = self.path("manager-program");
        fs::write(&manager, format!("manager {}", build.number)).unwrap();
        let file = self.path(&format!("bundle-{}.tar", build.number));
        let versions = database_versions();
        let contents = Contents {
            tree: &tree,
            manager: &manager,
            version: "0.1.0",
            build: build.number,
            commit: "abc",
            system: "linux",
            processor: std::env::consts::ARCH,
            glibc: "2.28",
            database: Database {
                oldest: versions[0],
                newest: versions[build.newest - 1],
            },
        };
        bundle::pack(&contents, &file).unwrap();
        file
    }

    pub(crate) fn signed(&self, build: &Build) -> PathBuf {
        let unsigned = self.bundle(build);
        let mut manifest = Vec::new();
        let mut archive = tar::Archive::new(fs::File::open(&unsigned).unwrap());
        for entry in archive.entries().unwrap() {
            let mut entry = entry.unwrap();
            if entry.path_bytes().as_ref() == b"manifest.json" {
                io::copy(&mut entry, &mut manifest).unwrap();
            }
        }
        let signature = self.path("signature.json");
        fs::write(&signature, self.keys.signature(&manifest).unwrap()).unwrap();
        let signed = self.path(&format!("signed-{}.tar", build.number));
        bundle::sign(&unsigned, &signature, &signed).unwrap();
        signed
    }

    pub(crate) fn key(&self) -> PathBuf {
        let file = self.path("own.pub");
        fs::write(&file, self.keys.public_key()).unwrap();
        file
    }

    pub(crate) fn install(&self, build: &Build) {
        let request = Install {
            bundle: unsigned(&self.bundle(build)),
            port: None,
            key: Some(self.key()),
            start: true,
        };
        self.manager().install(&request, &()).unwrap();
        self.db().execute_batch(SEED).unwrap();
        fs::write(self.root().join("data/plugins/clock.wasm"), "clock").unwrap();
    }

    pub(crate) fn db(&self) -> Connection {
        Connection::open(self.root().join("data/state").join(DATABASE_FILE)).unwrap()
    }

    pub(crate) fn place(&self) -> i64 {
        self.db()
            .query_row(
                "SELECT utf16_offset FROM reading_checkpoint WHERE principal_id='ada'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    pub(crate) fn read_on(&self, offset: i64) {
        self.db()
            .execute(
                "UPDATE reading_checkpoint SET utf16_offset=?, revision=revision+1, saved_at=saved_at+10",
                [offset],
            )
            .unwrap();
    }

    pub(crate) fn sessions(&self) -> i64 {
        self.db()
            .query_row("SELECT count(*) FROM reader_session", [], |row| row.get(0))
            .unwrap()
    }

    pub(crate) fn running(&self) -> u32 {
        let status = self.manager().status().unwrap();
        assert_eq!(status.service, Service::Running, "{status:?}");
        assert!(status.ready, "{status:?}");
        assert!(status.operation.is_none_or(|operation| operation.finished));
        status.release.unwrap().build
    }

    pub(crate) fn commands(&self) -> Vec<String> {
        self.computer.inner().commands.clone()
    }

    pub(crate) fn points(&self) -> Vec<(Step, String)> {
        self.computer.inner().points.clone()
    }

    pub(crate) fn forget_points(&self) {
        self.computer.inner().points.clear();
    }

    pub(crate) fn crash_at(&self, point: &(Step, String)) {
        self.computer.inner().crash = Some(point.clone());
    }

    pub(crate) fn breaks(&self, build: u32) {
        self.computer.inner().broken.push(build);
    }

    pub(crate) fn has_space(&self, bytes: u64) {
        self.computer.inner().space = Some(bytes);
    }

    pub(crate) fn has_an_owner(&self) {
        self.computer.inner().owner = Some("ada");
    }

    pub(crate) fn as_root(&self) {
        self.computer.inner().root = true;
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.computer.inner().enabled
    }

    pub(crate) fn power_returns(&self) {
        let enabled = {
            let mut state = self.computer.inner();
            state.units.clear();
            state.enabled
        };
        if enabled {
            self.computer.start(SERVICE).unwrap();
        }
    }

    pub(crate) fn updater_restarts(&self) {
        self.computer.set(UPDATER, Service::Stopped);
        self.computer.start(UPDATER).unwrap();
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
