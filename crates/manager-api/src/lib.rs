use workspace_hack as _;

mod agent;
mod answer;
mod checkup;
mod code;
#[cfg(feature = "contract")]
pub mod contract;
mod problem;
mod request;
mod setup;
mod step;

pub use agent::{Agent, AgentAccess, Call, Connect, Forgotten, ServerReply};
pub use answer::{
    Answer, Asked, Change, Connection, KeptWrites, Note, Operation, Outcome, Release, Result as Answered, Service,
    Status, Updates, schema,
};
pub use checkup::{Before, Check, Checkup, Condition, Entry, Finding, Logs, More};
pub use code::{Code, Exit, catalogue};
pub use problem::{Details, Problem};
pub use request::{Bundle, Install, Removal, Source, Start, Takeover, Trust, Wanted};
pub use setup::{
    Books, BooksAnswer, BooksFound, Guide, LibraryState, Need, Part, PartFound, PartState, Setup, SetupFacts,
    SetupFile, SetupState, Shelves, Tailscale,
};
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
    fn take_over(&self, request: &Takeover, watch: &dyn Watch) -> Result<Change, Problem>;
    fn give_back(&self, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem>;
    fn start(&self, request: Start) -> Result<Change, Problem>;
    fn stop(&self, dry_run: bool) -> Result<Change, Problem>;
    fn uninstall(&self, removal: &Removal) -> Result<Change, Problem>;
    fn status(&self) -> Result<Status, Problem>;
    fn setup(&self, request: &Setup, guide: &dyn Guide) -> Result<SetupState, Problem>;
    fn connect(&self) -> Result<Connection, Problem>;
    fn doctor(&self, fix: bool) -> Result<Checkup, Problem>;
    fn updates(&self, choose: Option<&Source>) -> Result<Updates, Problem>;
    fn logs(&self, number: Option<i64>) -> Result<Logs, Problem>;
}
