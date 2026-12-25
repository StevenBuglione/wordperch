use workspace_hack as _;

mod choices;
#[cfg(feature = "contract")]
pub mod contract;
mod speaker;

pub use choices::{Choices, Connect, Connected, KeyChange, Saved, Service};
pub use speaker::{Audio, Failure, MOST_TEXT, Pending, Reading, Request, Speaker, Voice, Word};
