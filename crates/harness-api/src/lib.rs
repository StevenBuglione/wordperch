use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
#[path = "../../../plugins/sdk/rust/src/manifest/harness.rs"]
mod harness;
#[path = "../../../plugins/sdk/rust/src/manifest/pages.rs"]
mod pages;
#[path = "../../../plugins/sdk/rust/src/manifest/protocol.rs"]
mod protocol;
mod reason;
mod session;
#[path = "../../../plugins/sdk/rust/src/manifest/supply.rs"]
mod supply;
#[path = "../../../plugins/sdk/rust/src/manifest/terminal.rs"]
mod terminal;
#[path = "../../../plugins/sdk/rust/src/manifest/thinking.rs"]
mod thinking;
#[path = "../../../plugins/sdk/rust/src/manifest/voice.rs"]
mod voice;

pub use harness::{Argument, HarnessSpec, Launch, ToolServer, Values};
pub use pages::{Checkbox, Page, VendorChoice, VendorLink, VendorQuestion};
pub use protocol::{Guard, Protocol};
pub use reason::{REASONS, SETTINGS, UNKNOWN, of_the_image, program_tool, reason, setting};
pub use session::{
    AccountState, Allowance, Conversation, EarlierMessage, Failure, Fault, Harness, Harnesses, Image, Input, Loaded,
    Model, Opened, Operation, OperationKind, Outcome, Output, Pending, Problem, Questions, Seen, Session, Speaker,
    Supplied, Support, Task, Tools, Usage, VoiceFunction, Voiced, WorkState,
};
pub use supply::{Disclosure, LibrarySource, ProgramSignIn, Source, Supply, SupplyLimits};
pub use terminal::{OwnerOnly, Phrases, StatusReport, Terminal};
pub use thinking::Thinking;
pub use voice::{ACTIONS, MODEL_SETTING, VoiceName, VoiceSpec};
