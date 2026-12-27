use workspace_hack as _;

mod actions;
mod agent;
#[cfg(feature = "contract")]
#[path = "../../../plugins/sdk/harness/src/checks.rs"]
pub mod checks;
mod choices;
#[cfg(feature = "contract")]
pub mod contract;
mod live;
mod service;

pub const LEFT: &str = "was signed out during the conversation";
pub const TURNED_OFF: &str = "was turned off during the conversation";
pub const QUESTION_WAITING: &str = "voice_question_waiting";

pub use actions::ActionGate;
pub use agent::{Abilities, About, Codes, Obstacle, Opened, Payer, Pending, Refusal, SAMPLE_RATE, Talking, VoiceAgent};
pub use choices::{Choices, Chosen, Consent, KeyChange, Saved, Service};
pub use live::{Asked, Behind, FINISH, GO_ON, LiveTool, LiveTools, OpenPage, Said, Sight, Unmet, Wrote};
pub use service::{Connect, Dial, Line, Plugged, VoiceFormat};
