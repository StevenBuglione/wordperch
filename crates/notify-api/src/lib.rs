use workspace_hack as _;

pub mod automations;
#[cfg(feature = "contract")]
pub mod contract;
pub mod hooks;
pub mod push;
pub mod sender;
pub mod targets;
pub mod vapid;
pub mod words;
