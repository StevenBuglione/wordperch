use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use wordperch_manager_api::{Code, Problem, Source as Chosen, Trust, Updates};

use crate::bundle::{Bundle, Manifest, order};
use crate::record::{Installation, Source};
use crate::{Host, Installer, failed, keys};

const MOST_FILES: usize = 500;

#[derive(Debug)]
pub(crate) struct Offered {
    pub(crate) file: PathBuf,
    pub(crate) manifest: Manifest,
}

fn refused(folder: &Path, why: &str) -> Problem {
    Problem::new(
        Code::SourceRefused,
        format!("New versions can't come from {}: {why}.", folder.display()),
    )
}

fn bundles(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let plain = |path: &PathBuf| {
        path.extension().is_some_and(|kind| kind == "tar")
            && fs::symlink_metadata(path).is_ok_and(|found| found.is_file())
    };
    let paths = entries.take(MOST_FILES).filter_map(Result::ok);
    paths.map(|entry| entry.path()).filter(plain).collect()
}

impl<H: Host> Installer<H> {
    fn check_source(&self, folder: &Path) -> Result<Source, Problem> {
        let real = fs::canonicalize(folder).map_err(|error| refused(folder, &error.to_string()))?;
        if !folder.is_absolute() || !real.is_dir() {
            return Err(refused(folder, "it isn't a folder"));
        }
        let own = fs::canonicalize(self.place.root()).map_err(|error| failed("find its own folder", &error))?;
        if real.starts_with(&own) || own.starts_with(&real) {
            return Err(refused(folder, "it holds WordPerch itself or belongs to it"));
        }
        Ok(Source::Folder(real))
    }

    pub(crate) fn updates_from(&self, choose: Option<&Chosen>) -> Result<Updates, Problem> {
        self.installed()?;
        if let Some(chosen) = choose {
            let source = match chosen {
                Chosen::Folder(folder) => Some(self.check_source(folder)?),
                Chosen::ByHand => None,
            };
            let lock = self.alone(&())?;
            let mut record = self.installed()?;
            record.source = source;
            self.save(&record)?;
            drop(lock);
            self.tell_all();
        }
        let record = self.installed()?;
        let newest = self.newest(&record)?;
        Ok(Updates {
            folder: record
                .source
                .map(|Source::Folder(folder)| folder.display().to_string()),
            newer: newest.as_ref().map(|offered| offered.manifest.release(false)),
            whats_new: newest.map(|offered| offered.manifest.whats_new).unwrap_or_default(),
        })
    }

    fn offered(&self, record: &Installation) -> Result<Vec<Offered>, Problem> {
        let Some(Source::Folder(folder)) = &record.source else {
            return Ok(Vec::new());
        };
        let current = self.current(record)?;
        let database = self.database()?;
        let keys = keys::trusted(record.own_key.as_deref());
        let fits = |manifest: &Manifest| {
            manifest.check_computer().is_ok()
                && manifest.opens(database)
                && order(&manifest.release(false), &current) == Ordering::Greater
        };
        Ok(bundles(folder)
            .into_iter()
            .filter_map(|file| {
                let manifest = Bundle::open(&file, &keys, Trust::Signed).ok()?.manifest;
                fits(&manifest).then_some(Offered { file, manifest })
            })
            .collect())
    }

    pub(crate) fn newest(&self, record: &Installation) -> Result<Option<Offered>, Problem> {
        let newer = |a: &Offered, b: &Offered| order(&a.manifest.release(false), &b.manifest.release(false));
        Ok(self.offered(record)?.into_iter().max_by(newer))
    }

    pub(crate) fn named(&self, record: &Installation, release: &str) -> Result<Option<Offered>, Problem> {
        let mut offered = self.offered(record)?.into_iter();
        Ok(offered.find(|offered| offered.manifest.name() == release))
    }
}
