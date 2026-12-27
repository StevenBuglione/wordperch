use workspace_hack as _;

mod agent;
mod ask;
mod back;
pub mod bundle;
mod connect;
mod doctor;
mod files;
mod health;
pub mod host;
mod install;
mod keys;
mod layout;
mod left_out;
mod lock;
mod operation;
mod record;
pub mod releases;
mod remove;
mod requests;
mod rollback;
mod run;
mod secure;
mod settings;
mod setup;
mod shelves;
mod source;
mod status;
mod steps;
mod takeover;
mod told;
mod uninstall;
mod units;
mod update;
pub mod web;

use std::io;
use std::path::PathBuf;

use wordperch_manager_api::{
    Bundle, Change, Checkup, Code, Connection, Guide, Install, Logs, Manager, Problem, Removal, Setup, SetupState,
    Source, Start, Status, Takeover, Trust, Updates, Watch,
};

pub use agent::Elsewhere;
pub use health::{Expected, Reach};
pub use host::{Host, Run, System};
pub use keys::read_key;
pub use layout::{
    ADDRESS_PROGRAM, ADDRESS_SERVICE, ADDRESS_WATCH, COMMAND, MANAGER_PROGRAM, Place, REQUEST_SERVICE, REQUEST_WATCH,
    SERVER_PROGRAM, SERVICE, UPDATER,
};
pub use lock::Lock;
pub use takeover::{BLOCK, OLD_SERVICE, OLD_TIMER};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outside {
    pub units: PathBuf,
    pub commands: PathBuf,
}

#[derive(Debug)]
pub struct Installer<H> {
    pub(crate) place: Place,
    pub(crate) outside: Outside,
    pub(crate) host: H,
}

impl<H: Host> Installer<H> {
    pub fn new(place: Place, outside: Outside, host: H) -> Self {
        Self { place, outside, host }
    }

    pub fn place(&self) -> &Place {
        &self.place
    }
}

impl<H: Host> Manager for Installer<H> {
    fn install(&self, request: &Install, watch: &dyn Watch) -> Result<Change, Problem> {
        self.install_bundle(request, watch)
    }

    fn update(&self, bundle: &Bundle, watch: &dyn Watch) -> Result<Change, Problem> {
        self.update_from(bundle, watch)
    }

    fn rollback(&self, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem> {
        self.roll_back(dry_run, watch)
    }

    fn take_over(&self, request: &Takeover, watch: &dyn Watch) -> Result<Change, Problem> {
        self.take_over_from(request, watch)
    }

    fn give_back(&self, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem> {
        self.give_back_to_old(dry_run, watch)
    }

    fn start(&self, request: Start) -> Result<Change, Problem> {
        self.start_server(request)
    }

    fn stop(&self, dry_run: bool) -> Result<Change, Problem> {
        self.stop_server(dry_run)
    }

    fn uninstall(&self, removal: &Removal) -> Result<Change, Problem> {
        self.remove_everything(removal)
    }

    fn status(&self) -> Result<Status, Problem> {
        self.look()
    }

    fn setup(&self, request: &Setup, guide: &dyn Guide) -> Result<SetupState, Problem> {
        self.guide_setup(request, guide)
    }

    fn connect(&self) -> Result<Connection, Problem> {
        self.make_link()
    }

    fn doctor(&self, fix: bool) -> Result<Checkup, Problem> {
        self.check_up(fix)
    }

    fn updates(&self, choose: Option<&Source>) -> Result<Updates, Problem> {
        self.updates_from(choose)
    }

    fn logs(&self, number: Option<i64>) -> Result<Logs, Problem> {
        self.recorded(number)
    }
}

pub(crate) fn failed(what: &str, error: &io::Error) -> Problem {
    let code = if error.kind() == io::ErrorKind::StorageFull {
        Code::DiskSpace
    } else {
        Code::Failed
    };
    Problem::new(code, format!("WordPerch couldn't {what}: {error}."))
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
}

pub(crate) fn unsigned(trust: Trust) -> bool {
    trust == Trust::Unsigned
}
