mod back;
mod mirror;
mod old;
mod plan;
mod run;
mod settings;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wordperch_manager_api::{Change, Code, Kind, Outcome, Problem, Progress, Step, Takeover, Watch};

use crate::bundle::Bundle;
use crate::operation::Operation;
use crate::record::Installation;
use crate::{Host, Installer, Lock, failed};

pub(crate) use old::Old;
pub use old::{BLOCK, OLD_SERVICE, OLD_TIMER};

pub(crate) const PREVIEW: &str = ".wordperch-preview";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TookOver {
    pub(crate) old: Old,
    pub(crate) backup: String,
    pub(crate) since: i64,
}

struct Checked {
    bundle: Bundle,
    old: Old,
    carried: settings::Carried,
    survey: mirror::Survey,
}

impl<H: Host> Installer<H> {
    pub(crate) fn take_over_from(&self, request: &Takeover, watch: &dyn Watch) -> Result<Change, Problem> {
        self.check_person()?;
        self.check_folder()?;
        self.check_units()?;
        let dry_run = request.bundle.dry_run;
        if !dry_run && self.unfinished()?.is_some() {
            drop(self.alone(watch)?);
        }
        let held = self.record()?;
        if let Some(record) = held.as_ref().filter(|record| record.complete) {
            return self.taken_already(record);
        }
        let mut checked = self.check_takeover(request)?;
        if dry_run {
            self.try_bundle(&mut checked.bundle)?;
            return Ok(self.planned_takeover(&checked));
        }
        crate::install::private_root(self.place.root()).map_err(|error| failed("make its folder", &error))?;
        let lock = Lock::alone(&self.place.lock())
            .map_err(|error| failed("lock the installation", &error))?
            .ok_or_else(|| self.busy())?;
        let operation = self.lay_out(&mut checked, request, held, watch)?;
        self.note_down(&operation)?;
        drop(lock);
        let done = self.hand_over(&operation.id, watch)?;
        self.outcome(&done, Outcome::TookOver)
    }

    fn taken_already(&self, record: &Installation) -> Result<Change, Problem> {
        let current = self.current(record)?;
        if record.took_over.is_none() {
            return Err(Problem::new(
                Code::OtherVersionInstalled,
                format!("{} is installed in {} already.", current.words(), self.place.shown()),
            )
            .because("A server can only be taken over into a new installation, so that two sets of data never mix."));
        }
        let mut change = self.change(Outcome::AlreadyInstalled, Some(current));
        change.address = Some(self.address(record)?);
        Ok(change)
    }

    fn check_takeover(&self, request: &Takeover) -> Result<Checked, Problem> {
        if self.place.data().exists() {
            return Err(Problem::new(
                Code::FolderRefused,
                format!("{} already holds books and data.", self.place.shown()),
            )
            .because("They come from an earlier installation, and a takeover never mixes them with the old server's. Move that folder away first."));
        }
        let mut bundle = self.open_bundle(&request.bundle, None)?;
        let mut old = self.find_old(&request.folder)?;
        let version = old.database()?;
        if !bundle.manifest.opens(version) {
            return Err(Problem::new(
                Code::BundleCantOpenData,
                format!(
                    "The old server's data is at database version {}, and this bundle opens {} to {}.",
                    version.unwrap_or_default(),
                    bundle.manifest.database.oldest,
                    bundle.manifest.database.newest
                ),
            ));
        }
        if bundle.manifest.build < old.release.build {
            return Err(Problem::new(
                Code::BundleOlder,
                format!(
                    "The bundle has build {}, and the old server is build {}.",
                    bundle.manifest.build, old.release.build
                ),
            )
            .because("The phone and TV apps compare build numbers, so the new server needs a higher one."));
        }
        drop(old.quiet()?);
        if self.place.settings().exists() {
            return Err(Problem::new(
                Code::FolderRefused,
                format!("{} already exists.", self.place.settings().display()),
            )
            .because("A takeover writes the old server's settings there, and doesn't replace yours. Move that file away first."));
        }
        let carried = settings::carried(&old, &self.place)?;
        let survey = mirror::survey(&old.data())?;
        self.check_space(
            bundle
                .manifest
                .unpacked_bytes()
                .saturating_add(survey.bytes.saturating_mul(2))
                .saturating_add(survey.database.saturating_mul(4))
                .saturating_add(carried.bytes),
        )?;
        bundle.check_contents()?;
        old.reached = carried
            .origin()
            .is_some_and(|base| self.host.reach(&old.expected(base)).is_ok());
        old.timer = self.host.is_enabled(OLD_TIMER);
        Ok(Checked {
            bundle,
            old,
            carried,
            survey,
        })
    }

    fn lay_out(
        &self,
        checked: &mut Checked,
        request: &Takeover,
        held: Option<Installation>,
        watch: &dyn Watch,
    ) -> Result<Operation, Problem> {
        let release = checked.bundle.manifest.release(checked.bundle.is_local());
        let mut record = held.unwrap_or_else(|| Installation::new(checked.old.port, None));
        record.port = checked.old.port;
        record.units = crate::units::all(&self.place, &self.outside)
            .map(|(path, _)| path)
            .to_vec();
        record.add(&release);
        self.save(&record)?;
        watch.told(&Progress::of(Kind::Takeover, Step::Unpack));
        self.unpack(&mut checked.bundle, &release.name)?;
        self.host.passed(Step::Unpack, "unpacked");
        self.check_programs(&self.place.release(&release.name))?;
        self.adopt_manager(&mut record, &release)?;
        self.point_to(&release)?;
        self.write_units()?;
        self.host.passed(Step::Unpack, "ready to begin");
        let mut operation = Operation::new(Kind::Takeover, checked.old.release.clone(), release)?;
        operation.unsigned = crate::unsigned(request.bundle.trust);
        operation.old = Some(checked.old.clone());
        Ok(operation)
    }

    fn try_bundle(&self, bundle: &mut Bundle) -> Result<(), Problem> {
        let beside: PathBuf = self.place.root().with_file_name(PREVIEW);
        let clear = || match std::fs::remove_dir_all(&beside) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(failed("clear the trial folder", &error)),
            _ => Ok(()),
        };
        if let Some(parent) = beside.parent() {
            std::fs::create_dir_all(parent).map_err(|error| failed("make a trial folder", &error))?;
        }
        clear()?;
        let tried = bundle.unpack(&beside).and_then(|()| self.check_programs(&beside));
        clear()?;
        tried
    }

    fn check_programs(&self, release: &std::path::Path) -> Result<(), Problem> {
        for name in [
            crate::SERVER_PROGRAM,
            "bin/wordperch-content-helper",
            crate::MANAGER_PROGRAM,
        ] {
            let program = release.join(name);
            if program.exists()
                && let Err(why) = self.host.starts(&program)
            {
                let mut problem = Problem::new(
                    Code::ProgramsDontStart,
                    format!("The bundle's programs don't start on this computer: {why}."),
                );
                problem.details.files = vec![name.to_owned()];
                return Err(problem);
            }
        }
        Ok(())
    }
}
