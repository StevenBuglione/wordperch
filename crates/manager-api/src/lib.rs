use workspace_hack as _;

mod answer;
#[cfg(feature = "contract")]
pub mod contract;
mod problem;
mod request;
mod step;

pub use answer::{
    Answer, Change, Connection, KeptWrites, Note, Operation, Outcome, Release, Result as Answered, Service, Status,
    schema,
};
pub use problem::{Code, Details, Exit, Problem};
pub use request::{Bundle, Install, Removal, Trust};
pub use step::{Kind, Progress, Step};

pub trait Watch {
    fn told(&self, progress: &Progress);
}

impl Watch for () {
    fn told(&self, _: &Progress) {}
}

pub trait Manager {
    fn install(&self, request: &Install, watch: &dyn Watch) -> Result<Change, Problem>;
    fn update(&self, bundle: &Bundle, watch: &dyn Watch) -> Result<Change, Problem>;
    fn rollback(&self, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem>;
    fn start(&self, dry_run: bool) -> Result<Change, Problem>;
    fn stop(&self, dry_run: bool) -> Result<Change, Problem>;
    fn uninstall(&self, removal: &Removal) -> Result<Change, Problem>;
    fn status(&self) -> Result<Status, Problem>;
    fn connect(&self) -> Result<Connection, Problem>;
}
