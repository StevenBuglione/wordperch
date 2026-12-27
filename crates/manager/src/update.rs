use std::cmp::Ordering;

use wordperch_manager_api::{Bundle as Asked, Change, Code, Kind, Outcome, Problem, Release, Service, Watch};

use crate::bundle::{Bundle, order, sha256};
use crate::operation::{Asked as By, Operation};
use crate::record::Installation;
use crate::{Host, Installer, SERVICE, failed};

#[derive(Debug, Clone)]
pub(crate) struct Named {
    pub(crate) release: String,
    pub(crate) by: By,
}

pub(crate) fn older(to: &Release, current: &Release) -> Problem {
    Problem::new(
        Code::BundleOlder,
        format!("The bundle has {}, and {} is installed.", to.words(), current.words()),
    )
}

impl<H: Host> Installer<H> {
    pub(crate) fn update_from(&self, asked: &Asked, watch: &dyn Watch) -> Result<Change, Problem> {
        self.update_for(asked, None, watch)
    }

    pub(crate) fn update_for(
        &self,
        asked: &Asked,
        server: Option<Named>,
        watch: &dyn Watch,
    ) -> Result<Change, Problem> {
        self.installed()?;
        self.host.check_services()?;
        if asked.dry_run {
            let record = self.installed()?;
            let current = self.current(&record)?;
            let bundle = self.check_update(asked, &record, &current)?;
            let to = bundle.manifest.release(bundle.is_local());
            return Ok(self.planned_update(current, &to));
        }
        let lock = self.alone(watch)?;
        let record = self.installed()?;
        let current = self.current(&record)?;
        let bundle = self.check_update(asked, &record, &current)?;
        let to = bundle.manifest.release(bundle.is_local());
        if server.as_ref().is_some_and(|server| server.release != to.name) {
            return Err(crate::requests::version_changed());
        }
        if to.name == current.name {
            let mut change = self.change(Outcome::AlreadyCurrent, Some(current));
            change.address = Some(self.address(&record)?);
            return Ok(change);
        }
        self.write_units()?;
        let mut operation = Operation::new(Kind::Update, current, to)?;
        let file = std::fs::canonicalize(&asked.file).map_err(|error| failed("find the bundle", &error))?;
        operation.bundle = Some(file);
        operation.manifest_sha256 = Some(sha256(&bundle.manifest_text));
        operation.asked = server.map(|server| server.by);
        operation.unsigned = crate::unsigned(asked.trust);
        operation.was_running = matches!(
            self.host.state(SERVICE),
            Service::Running | Service::Starting | Service::Failed
        );
        self.note_down(&operation)?;
        drop(lock);
        self.outcome(&self.hand_over(&operation.id, watch)?, Outcome::Updated)
    }

    pub(crate) fn outcome(&self, operation: &Operation, done: Outcome) -> Result<Change, Problem> {
        if let Some(problem) = &operation.problem {
            return Err(problem.clone());
        }
        let record = self.installed()?;
        let mut change = self.change(done, Some(operation.to.clone()));
        change.address = Some(self.address(&record)?);
        change.from = Some(operation.from.clone());
        change.kept.clone_from(&operation.kept);
        change.notes.clone_from(&operation.notes);
        Ok(change)
    }

    fn check_update(&self, asked: &Asked, record: &Installation, current: &Release) -> Result<Bundle, Problem> {
        let mut bundle = self.open_bundle(asked, record.own_key.as_deref())?;
        let to = bundle.manifest.release(bundle.is_local());
        if order(&to, current) == Ordering::Less {
            return Err(older(&to, current));
        }
        bundle.check_contents()?;
        self.check_space(self.room_for(&bundle))?;
        Ok(bundle)
    }

    pub(crate) fn room_for(&self, bundle: &Bundle) -> u64 {
        let database =
            std::fs::metadata(self.place.state().join(wordperch_store::DATABASE_FILE)).map_or(0, |found| found.len());
        bundle
            .manifest
            .unpacked_bytes()
            .saturating_add(database.saturating_mul(4))
    }

    fn planned_update(&self, from: Release, to: &Release) -> Change {
        let same = from.name == to.name;
        let mut change = self.change(
            if same {
                Outcome::AlreadyCurrent
            } else {
                Outcome::Planned
            },
            Some(to.clone()),
        );
        if !same {
            change.plan = vec![
                format!("Unpack {}", to.words()),
                "Try it on a copy of your data while the server keeps running".to_owned(),
                format!("Stop {}, back up your data and switch", from.words()),
                "Start the new version, and go back by itself if it isn't ready".to_owned(),
            ];
        }
        change.from = Some(from);
        change
    }
}
