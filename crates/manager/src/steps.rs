use std::time::{Duration, Instant};

use wordperch_manager_api::{Code, Problem, Release, Service, Trust};

use crate::bundle::Bundle;
use crate::files::{own_folder, private_folder};
use crate::layout::UNPACKING;
use crate::record::Installation;
use crate::{Host, Installer, MANAGER_PROGRAM, SERVICE, failed, remove};

const READY_LIMIT: Duration = Duration::from_secs(600);
const PAUSE: Duration = Duration::from_millis(500);
pub(crate) const MARGIN: u64 = 256 * 1024 * 1024;

impl<H: Host> Installer<H> {
    pub(crate) fn open_bundle(
        &self,
        request: &wordperch_manager_api::Bundle,
        own_key: Option<&str>,
    ) -> Result<Bundle, Problem> {
        let bundle = Bundle::open(&request.file, &crate::keys::trusted(own_key), request.trust)?;
        bundle.manifest.check_computer()?;
        self.check_blocked(&bundle.manifest.release(bundle.is_local()), own_key)?;
        self.check_database(&bundle)?;
        Ok(bundle)
    }

    pub(crate) fn database(&self) -> Result<Option<u64>, Problem> {
        let version = wordperch_store::replace::applied(&self.place.state())
            .map_err(|error| Problem::new(Code::Failed, format!("WordPerch couldn't look at your data: {error}.")))?;
        numbered(version)
    }

    fn check_database(&self, bundle: &Bundle) -> Result<(), Problem> {
        let version = self.database()?;
        if bundle.manifest.opens(version) {
            return Ok(());
        }
        let range = bundle.manifest.database;
        Err(Problem::new(
            Code::BundleCantOpenData,
            format!(
                "Your data is at database version {}, and this bundle opens {} to {}.",
                version.unwrap_or_default(),
                range.oldest,
                range.newest
            ),
        ))
    }

    pub(crate) fn check_space(&self, needed: u64) -> Result<(), Problem> {
        let root = self.place.root();
        let at = root.ancestors().find(|folder| folder.exists()).unwrap_or(root);
        let free = self
            .host
            .free_space(at)
            .map_err(|error| failed("measure the free space", &error))?;
        if free >= needed.saturating_add(MARGIN) {
            return Ok(());
        }
        let megabytes = |bytes: u64| bytes.div_ceil(1024 * 1024);
        Err(Problem::new(
            Code::DiskSpace,
            format!(
                "WordPerch needs {} MB of free space, and there are {} MB.",
                megabytes(needed.saturating_add(MARGIN)),
                megabytes(free)
            ),
        ))
    }

    pub(crate) fn unpack(&self, bundle: &mut Bundle, name: &str) -> Result<(), Problem> {
        let releases = self.place.releases();
        private_folder(&releases).map_err(|error| failed("make a folder for its versions", &error))?;
        let staging = releases.join(UNPACKING);
        remove::tree(self.place.root(), &staging)?;
        remove::tree(self.place.root(), &self.place.release(name))?;
        bundle.unpack(&staging)?;
        std::fs::rename(&staging, self.place.release(name))
            .and_then(|()| crate::files::sync_folder(&releases))
            .map_err(|error| failed("put the new version in its place", &error))
    }

    pub(crate) fn point_to(&self, release: &Release) -> Result<(), Problem> {
        let target = std::path::Path::new("releases").join(&release.name);
        crate::files::point(&self.place.current(), &target).map_err(|error| failed("switch versions", &error))
    }

    pub(crate) fn adopt_manager(&self, record: &mut Installation, release: &Release) -> Result<bool, Problem> {
        let older = |held: &Release| crate::bundle::order(release, held).is_lt() || held.name == release.name;
        if record.manager.as_ref().is_some_and(older) && self.place.manager_program().exists() {
            return Ok(true);
        }
        let doing = |error: &std::io::Error| failed("put the manager in its place", error);
        let managers = self.place.managers();
        private_folder(&managers).map_err(|error| doing(&error))?;
        let folder = managers.join(&release.name);
        remove::tree(self.place.root(), &folder)?;
        private_folder(&folder).map_err(|error| doing(&error))?;
        let program = folder.join("wordperch-manager");
        crate::files::copy_synced(
            &self.place.release(&release.name).join(MANAGER_PROGRAM),
            &program,
            0o755,
        )
        .and_then(|()| crate::files::sync_folder(&folder))
        .map_err(|error| doing(&error))?;
        if record.manager.is_some() && !self.host.reads_records(&program, self.place.root()) {
            remove::tree(self.place.root(), &folder)?;
            return Ok(false);
        }
        crate::files::point(&self.place.current_manager(), std::path::Path::new(&release.name))
            .map_err(|error| doing(&error))?;
        record.manager = Some(release.clone());
        self.save(record)?;
        if record.complete {
            drop(self.host.server(&crate::secure::renewal(&program, self.place.root())));
        }
        for entry in std::fs::read_dir(&managers).map_err(|error| doing(&error))? {
            let entry = entry.map_err(|error| doing(&error))?;
            if entry.file_name() != release.name.as_str() && own_folder(&entry.path()) {
                remove::tree(self.place.root(), &entry.path())?;
            }
        }
        Ok(true)
    }

    pub(crate) fn become_ready(&self, record: &Installation, release: &Release) -> Result<(), String> {
        let base = self.local_address(record).map_err(|problem| problem.message)?;
        let expected = self.expected(release, base).map_err(|problem| problem.message)?;
        let since = Instant::now();
        loop {
            let why = match self.host.ready(&expected) {
                Ok(()) => return Ok(()),
                Err(why) => why,
            };
            match self.host.state(SERVICE) {
                Service::Failed => return Err("it stopped by itself several times".to_owned()),
                Service::Stopped | Service::Missing => return Err("it isn't running".to_owned()),
                Service::Running | Service::Starting if since.elapsed() > READY_LIMIT => return Err(why),
                Service::Running | Service::Starting => self.host.pause(PAUSE),
            }
        }
    }

    pub(crate) fn bring_up(&self, record: &Installation, release: &Release) -> Result<(), String> {
        let base = self.local_address(record).map_err(|problem| problem.message)?;
        let expected = self.expected(release, base).map_err(|problem| problem.message)?;
        if self.host.state(SERVICE) == Service::Running && self.host.ready(&expected).is_ok() {
            return Ok(());
        }
        self.host.stop(SERVICE).map_err(|problem| problem.message)?;
        self.start_and_check(record, release)
    }

    pub(crate) fn start_and_check(&self, record: &Installation, release: &Release) -> Result<(), String> {
        self.host.start(SERVICE).map_err(|problem| problem.message)?;
        self.become_ready(record, release)
    }
}

pub(crate) fn numbered(version: Option<wordperch_store::SchemaVersion>) -> Result<Option<u64>, Problem> {
    let whole = |version: wordperch_store::SchemaVersion| {
        let first = version
            .as_str()
            .split('.')
            .next()
            .and_then(|number| number.parse().ok());
        first.ok_or_else(|| {
            Problem::new(
                Code::Failed,
                format!("Your data has a version WordPerch doesn't know: {version}."),
            )
        })
    };
    version.map(whole).transpose()
}

pub(crate) fn trust(unsigned: bool) -> Trust {
    if unsigned { Trust::Unsigned } else { Trust::Signed }
}
