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

pub use actions::ActionGate;
pub use agent::{Abilities, About, Codes, Obstacle, Opened, Payer, Pending, Refusal, SAMPLE_RATE, Talking, VoiceAgent};
pub use choices::{Choices, Chosen, Consent, KeyChange, Saved, Service};
pub use live::{Asked, Behind, LiveTool, LiveTools, OpenPage, Said, Sight, Unmet, Wrote};
pub use service::{Connect, Dial, Line, Plugged, VoiceFormat};
