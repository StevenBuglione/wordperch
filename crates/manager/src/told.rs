use std::fs;
use std::io;

use wordperch_manager_api::{Exit, Kind, Problem, Release, Step};
use wordperch_updates_api::{Back, Change, Fault, Kind as Told, Offer, Phase, STATE_FILE, STATE_FORMAT, State};

use crate::files::{private_folder, write_record};
use crate::operation::Operation;
use crate::record::{Installation, Source};
use crate::{Host, Installer, failed};

pub(crate) fn fault(problem: &Problem) -> Fault {
    Fault {
        code: problem.code.name(),
        cause: problem.code.cause().to_owned(),
        needs_person: problem.code.needs_person(),
    }
}

fn numbered(release: &Release, beside: &Release) -> String {
    if release.version == beside.version {
        format!("{} ({})", release.version, release.build)
    } else {
        release.version.clone()
    }
}

const fn progress(kind: Kind, step: Step) -> (Phase, u8) {
    match (kind, step) {
        (_, Step::Check) => (Phase::Preparing, 5),
        (_, Step::Unpack) => (Phase::Preparing, 15),
        (_, Step::Copy | Step::Rehearse) => (Phase::Trying, 35),
        (Kind::Rollback, Step::Stop) => (Phase::Restarting, 20),
        (_, Step::Stop) => (Phase::BackingUp, 60),
        (_, Step::Backup) => (Phase::BackingUp, 65),
        (Kind::Rollback, Step::GoBack) => (Phase::Restarting, 45),
        (_, Step::Switch) => (Phase::Restarting, 75),
        (_, Step::Start) => (Phase::Restarting, 80),
        (_, Step::Ready | Step::Compare) => (Phase::Checking, 90),
        (_, Step::Undo | Step::GoBack) => (Phase::Restarting, 95),
        (_, Step::Keep | Step::Address | Step::Books | Step::Person | Step::Done) => (Phase::Checking, 97),
    }
}

fn ending(operation: &Operation, problem: &Problem) -> Phase {
    match problem.code.exit() {
        Exit::WentBack | Exit::NotRunning => Phase::WentBack,
        Exit::Unexpected if operation.trail.contains(&Step::Stop) => Phase::WentBack,
        Exit::Unexpected
        | Exit::Arguments
        | Exit::BundleRefused
        | Exit::NotReadyForIt
        | Exit::Busy
        | Exit::NeedsAttention => Phase::Refused,
    }
}

fn change(operation: &Operation) -> Option<Change> {
    let kind = match operation.kind {
        Kind::Update => Told::Update,
        Kind::Rollback => Told::Back,
        Kind::Install | Kind::Setup | Kind::Takeover | Kind::GiveBack => return None,
    };
    let problem = operation.problem.as_ref().filter(|_| operation.finished);
    let (phase, percent) = match problem {
        Some(problem) => (ending(operation, problem), 100),
        None if operation.finished => (Phase::Done, 100),
        None => progress(operation.kind, operation.step),
    };
    let asked = operation.asked.as_ref();
    Some(Change {
        request: asked.map(|asked| asked.request.clone()),
        kind,
        version: numbered(&operation.to, &operation.from),
        phase,
        percent,
        automatic: asked.is_some_and(|asked| asked.automatic),
        at: operation.finished_at.unwrap_or(operation.started_at),
        problem: problem.map(fault),
        returned: operation.returned,
    })
}

impl<H: Host> Installer<H> {
    fn told(&self) -> State {
        let kept = fs::read(self.place.updates().join(STATE_FILE)).ok();
        kept.and_then(|text| State::read(&text)).unwrap_or_default()
    }

    fn write_told(&self, state: &State) -> io::Result<()> {
        private_folder(&self.place.updates())?;
        write_record(&self.place.updates().join(STATE_FILE), state)
    }

    pub(crate) fn tell(&self, edit: impl FnOnce(&mut State)) {
        let mut state = self.told();
        state.format = STATE_FORMAT;
        edit(&mut state);
        drop(self.write_told(&state));
    }

    pub(crate) fn tell_change(&self, operation: &Operation) {
        self.tell(|state| state.change = change(operation));
        if operation.finished {
            self.tell_all();
        }
    }

    pub(crate) fn tell_all(&self) {
        drop(self.tell_everything());
    }

    fn tell_everything(&self) -> Result<(), Problem> {
        let record = self.installed()?;
        let current = self.current(&record)?;
        let offer = self.newest(&record)?.map(|offered| {
            let release = offered.release;
            Offer {
                version: numbered(&release, &current),
                failed: record.failed.contains(&release.name),
                release: release.name,
                whats_new: offered.whats_new,
            }
        });
        let whats_new = self.manifest(&current)?.whats_new;
        let back = self.earlier(&record, &current)?;
        let ran = self.operation()?.as_ref().and_then(change);
        let mut state = State {
            format: STATE_FORMAT,
            source: record.source.is_some(),
            looked_at: self.looked_at(&record),
            offer,
            whats_new,
            back,
            ..self.told()
        };
        let refused_since = state.change.as_ref().is_some_and(|told| {
            told.phase == Phase::Refused && ran.as_ref().is_none_or(|ran| ran.phase.ended() && ran.at <= told.at)
        });
        if !refused_since {
            state.change = ran;
        }
        self.write_told(&state)
            .map_err(|error| failed("say how the update goes", &error))
    }

    fn looked_at(&self, record: &Installation) -> Option<i64> {
        match record.source.as_ref()? {
            Source::Folder(_) => Some(crate::now()),
            Source::Releases(_) => self
                .listing(&crate::keys::trusted(record.own_key.as_deref()))
                .map(|found| found.looked_at),
        }
    }

    fn earlier(&self, record: &Installation, current: &Release) -> Result<Option<Back>, Problem> {
        let Some(previous) = &record.previous else {
            return Ok(None);
        };
        let keeps_writing = self.manifest(&previous.release)?.opens(self.database()?);
        Ok((keeps_writing || previous.backup.is_some()).then(|| Back {
            release: previous.release.name.clone(),
            version: numbered(&previous.release, current),
            since: previous.since,
            keeps_writing,
        }))
    }

    pub(crate) fn version_in_words(&self, release: &str) -> String {
        let state = self.told();
        let offered = state.offer.map(|offer| (offer.release, offer.version));
        let earlier = state.back.map(|back| (back.release, back.version));
        let known = [offered, earlier].into_iter().flatten();
        let mut named = known.filter(|(name, _)| name == release);
        named.next().map_or_else(|| release.to_owned(), |(_, version)| version)
    }
}
