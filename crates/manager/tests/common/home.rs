use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_manager::bundle::{self, Contents, Database, database_versions};
use wordperch_manager::{ADDRESS_PROGRAM, Host as _, Installer, Reach, SERVER_PROGRAM, SERVICE, UPDATER};
use wordperch_manager_api::{Install, Manager as _, Problem, Service, Source, Step};
use wordperch_store::{DATABASE_FILE, Migration, migrations};
use wordperch_testkit::registry::Registry;
use wordperch_updates_api::{Asks, REQUEST_FILE, Request, STATE_FILE, State};

use super::{Build, Computer, Home, SEED, build, unsigned};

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
        if self.computer.inner().tailnet.offered {
            let program = tree.join(ADDRESS_PROGRAM);
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            fs::write(&program, "address").unwrap();
        }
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
            whats_new: &build.news(),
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

    pub(crate) fn shelf(&self) -> PathBuf {
        let folder = self.path("new-versions");
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    pub(crate) fn comes_out(&self, build: &Build) -> String {
        let signed = self.signed(build);
        fs::rename(&signed, self.shelf().join(signed.file_name().unwrap())).unwrap();
        let folder = Source::Folder(self.shelf());
        self.manager().updates(Some(&folder)).unwrap().newer.unwrap().name
    }

    pub(crate) fn asks(&self, asks: Asks, release: Option<&str>, automatic: bool) -> Result<(), Problem> {
        let id = format!("{:032x}", self.computer.inner().commands.len());
        let request = Request::new(id, asks, release.map(str::to_owned), automatic);
        self.leaves(&serde_json::to_vec(&request).unwrap());
        self.manager().answer_request()
    }

    pub(crate) fn leaves(&self, request: &[u8]) {
        fs::write(self.request(), request).unwrap();
    }

    pub(crate) fn request(&self) -> PathBuf {
        self.root().join("updates").join(REQUEST_FILE)
    }

    pub(crate) fn told(&self) -> State {
        State::read(&fs::read(self.root().join("updates").join(STATE_FILE)).unwrap()).unwrap()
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

    pub(crate) fn went_back_from_yearly_dates(to: &Build) -> Self {
        let yearly = |migration: &Migration| migration.version.as_str() == "148";
        let home = Self::new();
        home.install(&Build {
            newest: migrations().iter().position(yearly).unwrap(),
            ..build(1)
        });
        home.manager().update(&unsigned(&home.bundle(to)), &()).unwrap();
        home.db()
            .execute_batch(
                r#"INSERT INTO home_date(id,title,starts,ends,words,created_at,yearly) VALUES
                    ('fair','The fair','2020-07-04','2020-07-04','["fair"]',1800000000,1),
                    ('dance','The dance','2020-08-04','2020-08-04','["dance"]',1800000000,1)"#,
            )
            .unwrap();
        let kept = home.manager().rollback(false, &()).unwrap().kept.unwrap();
        assert!(
            kept.left_out
                .iter()
                .any(|line| line.starts_with("dates on the home page")),
            "{kept:?}"
        );
        home.db().execute("DELETE FROM home_date WHERE id='dance'", []).unwrap();
        home
    }

    pub(crate) fn yearly_dates(&self) -> Vec<String> {
        let db = self.db();
        let mut dates = db
            .prepare("SELECT id FROM home_date WHERE yearly=1 AND created_at=1800000000")
            .unwrap();
        dates
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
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

    pub(crate) fn reaches(&self, reach: Option<Reach>) {
        self.computer.inner().reach = reach;
    }

    pub(crate) fn takes_port(&self, port: u16) {
        self.computer.inner().taken.push(port);
    }

    pub(crate) fn starts_slowly(&self, looks: u32) {
        self.computer.inner().still_starting = looks;
    }

    pub(crate) fn stops(&self) -> u32 {
        self.computer.inner().stops
    }

    pub(crate) fn backups_fail(&self) {
        self.computer.inner().failed_backups = 1;
    }

    pub(crate) fn stops_starting_alone(&self) {
        let mut state = self.computer.inner();
        state.enabled.clear();
        state.lingering = false;
    }

    pub(crate) fn as_root(&self) {
        self.computer.inner().root = true;
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.computer.inner().enabled.contains(SERVICE)
    }

    pub(crate) fn power_returns(&self) {
        let enabled = {
            let mut state = self.computer.inner();
            state.units.clear();
            state.enabled.clone()
        };
        for unit in enabled {
            self.computer.start(&unit).unwrap();
        }
    }

    pub(crate) fn updater_restarts(&self) {
        self.computer.set(UPDATER, Service::Stopped);
        self.computer.start(UPDATER).unwrap();
    }
}
