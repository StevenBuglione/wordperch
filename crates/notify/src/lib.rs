use workspace_hack as _;

pub mod apns;
pub mod automations;
pub mod guard;
pub mod hooks;
pub mod push;
pub mod sender;
pub mod targets;
pub mod vapid;

#[derive(Debug, Clone, Copy, Default)]
pub struct Notify;
