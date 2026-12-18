//! Web Push, the APNs relay's client and reader automations (M7, #267).
//!
//! - [`apns`]: `wordperch relay`'s client for Apple's push service, which wakes iPhones and iPads (M10).
//! - [`push`]: readers' push devices, their checks and statements, and which Inbox news goes to a device when.
//! - [`vapid`]: the server's VAPID key, made in one transaction.
//! - [`guard`]: the one check for every address a device or reader asks the server to post to, resolved once.
//! - [`sender`]: sending one message, by Web Push or through the owner's relay.
//! - [`automations`]: readers' automations, their events' queue and what came of each delivery.
//! - [`targets`]: sending an event to a webhook, to Readwise or into a Markdown file.
//! - [`hooks`]: plugins' hooks as targets, behind the plugin host's seam.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod apns;
pub mod automations;
pub mod guard;
pub mod hooks;
pub mod push;
pub mod sender;
pub mod targets;
pub mod vapid;
