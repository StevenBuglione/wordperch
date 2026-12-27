mod list;

use std::cmp::Ordering;
use std::fs;
use std::path::PathBuf;

use reqwest::Url;
use serde::{Deserialize, Serialize};
use wordperch_artifacts::signing::{self, Keys};
use wordperch_manager_api::{
    Bundle, Change, Code, Install, Kind, Outcome, Problem, Progress, Release, Step, Trust, Wanted, Watch,
};

use crate::bundle::{order, sha256};
use crate::files::{private_folder, read_record, remove_file, write_record};
use crate::install::private_root;
use crate::record::{Installation, Source};
use crate::source::{At, Offered};
use crate::{Host, Installer, failed, keys};

pub use list::{Blocked, List, Published, make, write};

pub const RELEASES: &str = "https://github.com/StevenBuglione/wordperch/releases/download/downloads/";
const LIST: &str = "releases.json";
const SIGNATURE: &str = "releases.json.sigstore";
pub(crate) const KEPT: &str = "list.json";
const MOST_LISTED: u64 = 2 * 1024 * 1024;
const LARGEST_SIGNATURE: u64 = 64 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    address: String,
    list: String,
    signature: String,
    looked_at: i64,
}

#[derive(Debug)]
pub(crate) struct Listing {
    pub(crate) address: String,
    pub(crate) list: List,
    pub(crate) looked_at: i64,
}

fn list_refused(address: &str, why: &str) -> Problem {
    Problem::new(
        Code::ReleaseListRefused,
        format!("The list of releases at {address} was refused: {why}."),
    )
}

fn unreachable(address: &str, why: &str) -> Problem {
    Problem::new(
        Code::ReleasesUnreachable,
        format!("WordPerch couldn't get {address}: {why}."),
    )
}

pub(crate) fn address(text: &str) -> Result<String, Problem> {
    let refused = |why: &str| {
        Problem::new(
            Code::SourceRefused,
            format!("New versions can't come from {text}: {why}."),
        )
    };
    let mut url = Url::parse(text).map_err(|_| refused("it isn't an address"))?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1"));
    if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
        return Err(refused("it has to begin with https://"));
    }
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return Err(refused("it may hold only a host and a path"));
    }
    if !url.path().ends_with('/') {
        url.set_path(&format!("{}/", url.path()));
    }
    Ok(url.into())
}

fn beside(address: &str, file: &str) -> Result<String, Problem> {
    let refused = || list_refused(address, "it names a file on another server");
    let base = Url::parse(address).map_err(|_| refused())?;
    let url = base.join(file).map_err(|_| refused())?;
    if url.origin() == base.origin() {
        Ok(url.into())
    } else {
        Err(refused())
    }
}

fn checked(kept: &Kept, keys: &Keys) -> Result<List, Problem> {
    let refused = |why: &str| list_refused(&kept.address, why);
    let digest = format!("sha256:{}", sha256(kept.list.as_bytes()));
    signing::signer(kept.signature.as_bytes(), &digest, keys)
        .ok_or_else(|| refused("its signature doesn't match, or its key isn't trusted here"))?;
    List::read(kept.list.as_bytes()).ok_or_else(|| refused("this version of WordPerch can't read it"))
}

fn is_version(release: &Release, version: &str) -> bool {
    version == release.version || version == format!("{}-{}", release.version, release.build)
}

impl Published {
    fn offered(self, address: String) -> Offered {
        Offered {
            release: self.release(),
            whats_new: self.whats_new.clone(),
            at: At::Page(address, Box::new(self)),
        }
    }
}

fn blocked_here(release: &Release, why: &str) -> Problem {
    Problem::new(
        Code::VersionBlocked,
        format!("{} was withdrawn: {why}", release.words()),
    )
}

impl<H: Host> Installer<H> {
    pub(crate) fn listing(&self, keys: &Keys) -> Option<Listing> {
        let kept: Kept = read_record(&self.place.downloads().join(KEPT)).ok()??;
        let list = checked(&kept, keys).ok()?;
        Some(Listing {
            address: kept.address,
            list,
            looked_at: kept.looked_at,
        })
    }

    pub(crate) fn look_for_releases(&self, address: &str, keys: &Keys) -> Result<Listing, Problem> {
        if keys.is_empty() {
            return Err(list_refused(address, "this installation has no key to check it with"));
        }
        let get = |name: &str, limit| {
            let url = format!("{address}{name}");
            let bytes = self.host.read(&url, limit).map_err(|why| unreachable(&url, &why))?;
            String::from_utf8(bytes).map_err(|_| list_refused(address, "it isn't text"))
        };
        let kept = Kept {
            list: get(LIST, MOST_LISTED)?,
            signature: get(SIGNATURE, LARGEST_SIGNATURE)?,
            address: address.to_owned(),
            looked_at: crate::now(),
        };
        let list = checked(&kept, keys)?;
        let before = self.listing(keys).filter(|found| found.address == address);
        if before.is_some_and(|found| found.list.number > list.number) {
            return Err(list_refused(address, "it is older than the one seen before"));
        }
        let folder = self.place.downloads();
        private_folder(&folder)
            .and_then(|()| write_record(&folder.join(KEPT), &kept))
            .map_err(|error| failed("keep the list of releases", &error))?;
        Ok(Listing {
            address: kept.address,
            list,
            looked_at: kept.looked_at,
        })
    }

    pub(crate) fn check_blocked(&self, release: &Release, own_key: Option<&str>) -> Result<(), Problem> {
        let found = self.listing(&keys::trusted(own_key));
        let why = found.and_then(|found| found.list.why_blocked(release).map(str::to_owned));
        why.map_or(Ok(()), |why| Err(blocked_here(release, &why)))
    }

    fn download(&self, address: &str, published: &Published) -> Result<PathBuf, Problem> {
        let url = beside(address, &published.file)?;
        self.forget_downloads();
        self.check_space(published.bytes)?;
        let folder = self.place.downloads();
        private_folder(&folder).map_err(|error| failed("make a folder for the download", &error))?;
        let file = folder.join(format!("{}.tar", published.name));
        self.host
            .download(&url, &published.sha256, published.bytes, &file)
            .inspect_err(|_| self.forget_downloads())
            .map_err(|why| unreachable(&url, &why))?;
        Ok(file)
    }

    pub(crate) fn forget_downloads(&self) {
        if !matches!(self.unfinished(), Ok(None)) {
            return;
        }
        let Ok(entries) = fs::read_dir(self.place.downloads()) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            if entry.path().extension().is_some_and(|kind| kind == "tar") {
                drop(remove_file(&entry.path()));
            }
        }
    }

    fn leave_nothing(&self) {
        self.forget_downloads();
        if matches!(self.record(), Ok(None)) {
            drop(remove_file(&self.place.downloads().join(KEPT)));
            drop(fs::remove_dir(self.place.downloads()));
            drop(fs::remove_dir(self.place.root()));
        }
    }

    fn origin(wanted: &Wanted, record: Option<&Installation>) -> Result<Source, Problem> {
        if let Some(from) = &wanted.from {
            return Ok(Source::Releases(address(from)?));
        }
        let chosen = record.and_then(|record| record.source.clone());
        Ok(chosen.unwrap_or_else(|| Source::Releases(RELEASES.to_owned())))
    }

    fn choose(found: &Listing, wanted: &Wanted) -> Result<Published, Problem> {
        let Some(version) = &wanted.version else {
            let newest = found.list.newest(|_| true).cloned();
            return newest.ok_or_else(|| Self::missing("There is no release for this computer yet."));
        };
        if let Some(found) = found.list.newest(|published| is_version(&published.release(), version)) {
            return Ok(found.clone());
        }
        let named = found
            .list
            .releases
            .iter()
            .find(|published| is_version(&published.release(), version));
        let blocked = named.and_then(|published| {
            let release = published.release();
            let why = found.list.why_blocked(&release)?;
            Some(blocked_here(&release, why))
        });
        Err(blocked.unwrap_or_else(|| Self::missing(&format!("There is no release {version} for this computer."))))
    }

    fn missing(why: &str) -> Problem {
        Problem::new(Code::ReleaseMissing, why)
    }

    pub fn install_published(&self, wanted: &Wanted, request: &Install, watch: &dyn Watch) -> Result<Change, Problem> {
        self.check_person()?;
        self.check_folder()?;
        let held = self.record()?;
        let given = wanted.key.as_deref().map(crate::read_key).transpose()?;
        let own_key = given.or_else(|| held.as_ref().and_then(|record| record.own_key.clone()));
        let Source::Releases(address) = Self::origin(wanted, None)? else {
            return Err(self.not_installed());
        };
        watch.told(&Progress::of(Kind::Install, Step::Check));
        private_root(self.place.root()).map_err(|error| failed("make its folder", &error))?;
        let installed = self.install_from(&address, own_key.as_deref(), wanted, request, watch);
        self.leave_nothing();
        let change = installed?;
        if change.outcome == Outcome::Installed {
            let lock = self.alone(watch)?;
            let mut record = self.installed()?;
            record.source = Some(Source::Releases(address));
            self.save(&record)?;
            drop(lock);
            self.tell_all();
        }
        Ok(change)
    }

    fn install_from(
        &self,
        address: &str,
        own_key: Option<&str>,
        wanted: &Wanted,
        request: &Install,
        watch: &dyn Watch,
    ) -> Result<Change, Problem> {
        let found = self.look_for_releases(address, &keys::trusted(own_key))?;
        let published = Self::choose(&found, wanted)?;
        if let Some(record) = self.record()?.filter(|record| record.complete) {
            return self.already_installed(&record, &published.release(), request);
        }
        let mut request = request.clone();
        request.bundle.file = self.bundle_at(&At::Page(found.address, Box::new(published)), own_key)?;
        request.bundle.trust = Trust::Signed;
        self.install_bundle(&request, watch)
    }

    pub fn update_published(&self, wanted: &Wanted, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem> {
        let record = self.installed()?;
        self.host.check_services()?;
        drop(self.alone(watch)?);
        let current = self.current(&record)?;
        watch.told(&Progress::of(Kind::Update, Step::Check));
        let found = self.wanted_update(wanted, &record)?;
        let Some(Offered { release: to, at, .. }) = found.filter(|found| found.release.name != current.name) else {
            let mut change = self.change(Outcome::AlreadyCurrent, Some(current));
            change.address = Some(self.address(&record)?);
            return Ok(change);
        };
        if order(&to, &current) == Ordering::Less {
            return Err(crate::update::older(&to, &current));
        }
        let bundle = Bundle {
            file: self.bundle_at(&at, record.own_key.as_deref())?,
            trust: Trust::Signed,
            dry_run,
        };
        let updated = self.update_for(&bundle, None, watch);
        self.forget_downloads();
        updated
    }

    fn wanted_update(&self, wanted: &Wanted, record: &Installation) -> Result<Option<Offered>, Problem> {
        let folder = match Self::origin(wanted, Some(record))? {
            Source::Folder(folder) => folder,
            Source::Releases(address) => {
                let found = self.look_for_releases(&address, &keys::trusted(record.own_key.as_deref()))?;
                return Ok(Some(Self::choose(&found, wanted)?.offered(address)));
            }
        };
        let version = wanted.version.as_deref();
        let offered = self.offered(record)?.into_iter();
        let fitting = offered.filter(|offered| version.is_none_or(|version| is_version(&offered.release, version)));
        let newest = fitting.max_by(|a, b| order(&a.release, &b.release));
        if newest.is_none() && version.is_some() {
            return Err(Self::missing(&format!(
                "There is no such newer version in {}.",
                folder.display()
            )));
        }
        Ok(newest)
    }

    pub(crate) fn bundle_at(&self, at: &At, own_key: Option<&str>) -> Result<PathBuf, Problem> {
        match at {
            At::File(file) => Ok(file.clone()),
            At::Page(address, published) => {
                let file = self.download(address, published)?;
                let opened = crate::bundle::Bundle::open(&file, &keys::trusted(own_key), Trust::Signed);
                let same = opened.map(|bundle| published.is_in(&bundle.manifest));
                if same.as_ref().is_ok_and(|same| *same) {
                    return Ok(file);
                }
                self.forget_downloads();
                Err(same
                    .err()
                    .unwrap_or_else(|| list_refused(address, "it names another version than the file holds")))
            }
        }
    }

    pub(crate) fn on_page(
        &self,
        address: &str,
        own_key: Option<&str>,
        fits: impl Fn(&Published) -> bool,
    ) -> Vec<Offered> {
        let kept = self.listing(&keys::trusted(own_key));
        let Some(found) = kept.filter(|found| found.address == address) else {
            return Vec::new();
        };
        let newest = found.list.newest(fits).cloned();
        newest
            .map(|published| published.offered(found.address))
            .into_iter()
            .collect()
    }
}
