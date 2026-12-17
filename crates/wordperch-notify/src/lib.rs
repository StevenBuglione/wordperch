//! Web Push, the APNs relay's client and reader automations (M7, #267).
//!
//! - [`push`]: readers' push devices, their checks and statements, and which Inbox news goes to a device when.
//! - [`vapid`]: the server's VAPID key, made in one transaction.
//! - [`guard`]: the one check for every address a device or reader asks the server to post to, resolved once.
//! - [`sender`]: sending one message, by Web Push or through the owner's relay.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod guard;
pub mod push;
pub mod sender;
pub mod vapid;
