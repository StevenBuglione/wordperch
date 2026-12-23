use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
#[path = "../../../plugins/sdk/rust/src/manifest/harness.rs"]
mod harness;
#[path = "../../../plugins/sdk/rust/src/manifest/protocol.rs"]
mod protocol;
mod session;
#[path = "../../../plugins/sdk/rust/src/manifest/supply.rs"]
mod supply;
#[path = "../../../plugins/sdk/rust/src/manifest/voice.rs"]
mod voice;

pub use harness::{Argument, HarnessSpec, Launch, ToolServer, Values};
pub use protocol::{Guard, Protocol};
pub use session::{
    AccountState, Conversation, EarlierMessage, Failure, Fault, Harness, Harnesses, Image, Input, Loaded, Model,
    Opened, Operation, OperationKind, Outcome, Output, Pending, Problem, Session, Speaker, Supplied, Support, Task,
    Tools, Usage, VoiceFunction, WorkState,
};
pub use supply::{LibrarySource, ProgramSignIn, Source, Supply, SupplyLimits};
pub use voice::{ACTIONS, MODEL_SETTING, VoiceName, VoiceSpec};
