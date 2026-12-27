use wordperch_manager_api::{Change, Code, Kind, Outcome, Problem, Service, Watch};

use crate::operation::Operation;
use crate::update::Named;
use crate::{Host, Installer, SERVICE};

impl<H: Host> Installer<H> {
    pub(crate) fn roll_back(&self, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem> {
        self.roll_back_for(dry_run, None, watch)
    }

    pub(crate) fn roll_back_for(
        &self,
        dry_run: bool,
        server: Option<Named>,
        watch: &dyn Watch,
    ) -> Result<Change, Problem> {
        self.installed()?;
        self.host.check_services()?;
        let lock = if dry_run { None } else { Some(self.alone(watch)?) };
        let record = self.installed()?;
        let current = self.current(&record)?;
        let previous = record.previous.clone().ok_or_else(|| {
            Problem::new(
                Code::NothingToGoBackTo,
                format!("{} is the only version here.", current.words()),
            )
        })?;
        if server
            .as_ref()
            .is_some_and(|server| server.release != previous.release.name)
        {
            return Err(crate::requests::version_changed());
        }
        let opens = self.manifest(&previous.release)?.opens(self.database()?);
        if !opens && previous.backup.is_none() {
            return Err(Problem::new(
                Code::NothingToGoBackTo,
                format!(
                    "{} can't open your data, and there is no backup from before the update.",
                    previous.release.words()
                ),
            ));
        }
        if dry_run {
            let mut change = self.change(Outcome::Planned, Some(previous.release.clone()));
            change.plan.push(format!("Stop {}", current.words()));
            if !opens {
                change.plan.extend(
                    [
                        "Save what was written since the update to a file, then put back the data from just before it",
                        "Add what readers wrote since: places, notes, the Notebook, chats and settings",
                        "Name what the older version can't store, and keep it in the file. New loans, automations and agreements with an AI service aren't added",
                    ]
                    .map(str::to_owned),
                );
            }
            change.plan.push(format!("Start {}", previous.release.words()));
            change.from = Some(current);
            return Ok(change);
        }
        self.write_units()?;
        let mut operation = Operation::new(Kind::Rollback, current, previous.release)?;
        operation.backup = previous.backup;
        operation.asked = server.map(|server| server.by);
        operation.was_running = matches!(
            self.host.state(SERVICE),
            Service::Running | Service::Starting | Service::Failed
        );
        self.note_down(&operation)?;
        drop(lock);
        self.outcome(&self.hand_over(&operation.id, watch)?, Outcome::WentBack)
    }
}
