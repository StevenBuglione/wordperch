#![allow(dead_code, reason = "each test file uses its own part of the stand-in computer")]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;
use wordperch_address_api::program::{Said, Told};
use wordperch_manager::bundle::{self, Contents, Database, database_versions};
use wordperch_manager::{Expected, Host, Installer, Outside, Place, Reach, Run, SERVER_PROGRAM, SERVICE, UPDATER};
use wordperch_manager_api::{
    Bundle, Guide, Install, Manager as _, Problem, Service, Setup, SetupState, Start, Step, Trust,
};
use wordperch_store::DATABASE_FILE;
use wordperch_store::rusqlite::Connection;

const ORIGIN: &str = "https://books.example.com";
const LITTLE: u64 = 5 * 1024 * 1024;

pub(crate) fn public(path: &str) -> String {
    format!("{ORIGIN}{path}")
}

#[derive(Debug, Default)]
struct State {
    units: BTreeMap<String, Service>,
    is_off: bool,
    is_full: bool,
    taken: Vec<u16>,
    reach: Option<Reach>,
    power_goes: bool,
}

#[derive(Debug, Clone)]
struct Computer {
    state: Arc<Mutex<State>>,
    home: PathBuf,
}

struct PowerCut;

pub(crate) struct Desk {
    folder: tempfile::TempDir,
    computer: Computer,
}

fn value(run: &Run, name: &str) -> PathBuf {
    let found = run.environment.iter().rev().find(|(held, _)| held == name);
    found.map(|(_, value)| PathBuf::from(value)).unwrap()
}

impl Computer {
    fn inner(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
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
        let run = self.installer().serving().ok()??;
        let port = value(&run, "WORDPERCH_PORT").to_str()?.parse().ok()?;
        let opened = wordperch_store::migrate(
            &value(&run, "WORDPERCH_STATE_DIR"),
            &value(&run, "WORDPERCH_ASSETS_DIR"),
        );
        let key = wordperch_crypto::tink::read_key(&value(&run, "WORDPERCH_KEY_FILE"));
        let works = opened.is_ok() && key.is_ok() && self.is_port_free(port);
        Some(if works { Service::Running } else { Service::Failed })
    }
}

impl Host for Computer {
    fn read(&self, _: &str, _: u64) -> Result<Vec<u8>, String> {
        Err("this computer has no network".to_owned())
    }

    fn download(&self, _: &str, _: &str, _: u64, _: &Path) -> Result<(), String> {
        Err("this computer has no network".to_owned())
    }

    fn is_root(&self) -> bool {
        false
    }

    fn check_services(&self) -> Result<(), Problem> {
        Ok(())
    }

    fn reload(&self) -> Result<(), Problem> {
        Ok(())
    }

    fn enable(&self, _: &str) -> Result<(), Problem> {
        self.inner().is_off = false;
        Ok(())
    }

    fn disable(&self, _: &str) -> Result<(), Problem> {
        self.inner().is_off = true;
        Ok(())
    }

    fn start(&self, unit: &str) -> Result<(), Problem> {
        if unit == UPDATER {
            return self.installer().resume();
        }
        if unit != SERVICE {
            self.inner().units.insert(unit.to_owned(), Service::Running);
        } else if let Some(service) = self.serve() {
            self.inner().units.insert(unit.to_owned(), service);
        }
        Ok(())
    }

    fn stop(&self, unit: &str) -> Result<(), Problem> {
        self.inner().units.insert(unit.to_owned(), Service::Stopped);
        Ok(())
    }

    fn state(&self, unit: &str) -> Service {
        if !self.home.join("units").join(unit).exists() {
            return Service::Missing;
        }
        self.inner().units.get(unit).copied().unwrap_or(Service::Stopped)
    }

    fn is_enabled(&self, _: &str) -> bool {
        !self.inner().is_off
    }

    fn starts_with_computer(&self) -> bool {
        true
    }

    fn start_with_computer(&self) -> bool {
        true
    }

    fn server(&self, run: &Run) -> Result<String, String> {
        let output = Command::new(&run.program)
            .args(&run.args)
            .env_clear()
            .envs(run.environment.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(String::from_utf8(output.stdout).unwrap().trim().to_owned())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    }

    fn starts(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }

    fn served(&self, _: &str) -> Option<(String, i64)> {
        None
    }

    fn trial(&self, _: &Run, _: &Expected, _: Duration) -> Result<(), String> {
        Ok(())
    }

    fn ready(&self, _: &Expected) -> Result<(), String> {
        if self.state(SERVICE) == Service::Running {
            Ok(())
        } else {
            Err("it doesn't answer".to_owned())
        }
    }

    fn about_address(&self, _: &Path, _: &Said) -> io::Result<Told> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn reach(&self, _: &Expected) -> Result<(), Reach> {
        self.inner().reach.map_or(Ok(()), Err)
    }

    fn kavita(&self) -> Option<String> {
        None
    }

    fn reads_records(&self, _: &Path, _: &Path) -> bool {
        true
    }

    fn is_port_free(&self, port: u16) -> bool {
        !self.inner().taken.contains(&port)
    }

    fn free_port(&self) -> io::Result<u16> {
        Ok(4000)
    }

    fn free_space(&self, _: &Path) -> io::Result<u64> {
        Ok(if self.inner().is_full { LITTLE } else { u64::MAX })
    }

    fn pause(&self, _: Duration) {}

    fn passed(&self, step: Step, _: &'static str) {
        if step == Step::Switch && std::mem::take(&mut self.inner().power_goes) {
            std::panic::resume_unwind(Box::new(PowerCut));
        }
    }
}

impl Desk {
    pub(crate) fn clean() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let computer = Computer {
            state: Arc::default(),
            home: folder.path().to_owned(),
        };
        Self { folder, computer }
    }

    pub(crate) fn sets_up(&self, request: &Setup, guide: &dyn Guide) -> Result<SetupState, Problem> {
        self.computer.installer().setup(request, guide)
    }

    pub(crate) fn installed() -> Self {
        let desk = Self::clean();
        let request = Install {
            bundle: desk.bundle(1),
            port: Some(8785),
            key: None,
            start: true,
        };
        desk.computer.installer().install(&request, &()).unwrap();
        desk.fill();
        desk.add_setting(&format!("WORDPERCH_PUBLIC_ORIGIN={ORIGIN}"));
        desk
    }

    fn fill(&self) {
        let db = self.db();
        db.execute_batch(
            "INSERT OR IGNORE INTO installation(singleton,id) VALUES(1,'home');
             INSERT INTO library_connection(id,generation,base_url) VALUES('main',1,'https://library.invalid'),
               ('shelf',NULL,'folder:shelf');
             INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
               VALUES('ada-id','main','1','Ada Lovelace',x'01',1);
             UPDATE installation SET owner='ada-id';
             INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
               VALUES('shelf','shelf','Shelf','folder',1,x'01',1);
             INSERT INTO folder_source(connection_id,directory,writable,device) VALUES('shelf','/books',0,'d');
             INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,created_at,updated_at)
               VALUES('n','ada-id','b','e','c1.xhtml',0,5,'words',1,1);",
        )
        .unwrap();
        let sealed = wordperch_crypto::tink::read_key(&self.key())
            .unwrap()
            .encrypt(b"secret", b"")
            .unwrap();
        db.execute(
            "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES('speech.key',?,1)",
            [sealed],
        )
        .unwrap();
    }

    pub(crate) fn bundle(&self, build: u32) -> Bundle {
        let tree = self.path(&format!("tree-{build}"));
        for folder in ["bin", "web"] {
            fs::create_dir_all(tree.join(folder)).unwrap();
        }
        let program = tree.join(SERVER_PROGRAM);
        let script = format!("#!/bin/sh\nexec '{}' \"$@\"\n", env!("CARGO_BIN_EXE_wordperch"));
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(tree.join("web/index.html"), format!("reader {build}")).unwrap();
        let manager = self.path("manager-program");
        fs::write(&manager, format!("manager {build}")).unwrap();
        let versions = database_versions();
        let contents = Contents {
            tree: &tree,
            manager: &manager,
            version: "0.1.0",
            build,
            commit: "abc",
            system: "linux",
            processor: std::env::consts::ARCH,
            glibc: "2.28",
            database: Database {
                oldest: *versions.first().unwrap(),
                newest: *versions.last().unwrap(),
            },
            whats_new: &[],
        };
        let file = self.path(&format!("bundle-{build}.tar"));
        bundle::pack(&contents, &file).unwrap();
        Bundle {
            file,
            trust: Trust::Unsigned,
            dry_run: false,
        }
    }

    pub(crate) fn prints(&self, words: &[&str]) -> Value {
        let manager = self.computer.installer();
        let shown = match words {
            ["doctor"] => serde_json::to_value(manager.doctor(false).unwrap()),
            ["doctor", "--fix"] => serde_json::to_value(manager.doctor(true).unwrap()),
            ["logs"] => serde_json::to_value(manager.logs(None).unwrap()),
            ["logs", number] => serde_json::to_value(manager.logs(Some(number.parse().unwrap())).unwrap()),
            ["status"] => serde_json::to_value(manager.status().unwrap()),
            ["connect"] => serde_json::to_value(manager.connect().unwrap()),
            ["setup"] => serde_json::to_value(manager.setup(&Setup::default(), &()).unwrap()),
            ["start"] => serde_json::to_value(manager.start(Start::default()).map_err(|problem| problem.code)),
            ["start", "--port", port] => {
                let request = Start {
                    port: Some(port.parse().unwrap()),
                    dry_run: false,
                };
                serde_json::to_value(manager.start(request).unwrap())
            }
            ["admin" | "backup", ..] => {
                let words: Vec<OsString> = words.iter().map(Into::into).collect();
                let (run, _lock) = manager.server_command(&words).unwrap();
                serde_json::to_value(self.computer.server(&run).unwrap())
            }
            other => panic!("the output names a command nobody has: {other:?}"),
        };
        shown.unwrap()
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub(crate) fn state(&self) -> PathBuf {
        self.path("wordperch/data/state")
    }

    pub(crate) fn key(&self) -> PathBuf {
        self.path("wordperch/data/key.tink")
    }

    pub(crate) fn db(&self) -> Connection {
        Connection::open(self.state().join(DATABASE_FILE)).unwrap()
    }

    pub(crate) fn sql(&self, text: &str) {
        self.db().execute_batch(text).unwrap();
    }

    pub(crate) fn notes(&self) -> i64 {
        self.db()
            .query_row("SELECT count(*) FROM reader_note WHERE id='n'", [], |row| row.get(0))
            .unwrap()
    }

    pub(crate) fn service(&self) -> Service {
        self.computer.state(SERVICE)
    }

    pub(crate) fn stop(&self) {
        self.computer.installer().stop(false).unwrap();
    }

    pub(crate) fn turn_off(&self) {
        self.computer.inner().is_off = true;
    }

    pub(crate) fn fill_disk(&self) {
        self.computer.inner().is_full = true;
    }

    pub(crate) fn take_port(&self, port: u16) {
        self.computer.inner().taken.push(port);
    }

    pub(crate) fn reaches(&self, reach: Reach) {
        self.computer.inner().reach = Some(reach);
    }

    pub(crate) fn update(&self) {
        self.computer.installer().update(&self.bundle(2), &()).unwrap();
    }

    pub(crate) fn update_without_power(&self) {
        self.computer.inner().power_goes = true;
        let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.update()));
        assert!(cut.is_err_and(|cause| cause.is::<PowerCut>()));
        self.computer.inner().units.clear();
    }

    fn settings(&self) -> PathBuf {
        self.path("wordperch/settings.env")
    }

    pub(crate) fn add_setting(&self, line: &str) {
        let held = fs::read_to_string(self.settings()).unwrap_or_default();
        fs::write(self.settings(), format!("{}\n{line}\n", held.trim_end())).unwrap();
    }

    pub(crate) fn forget_settings(&self) {
        fs::write(self.settings(), "").unwrap();
    }
}
