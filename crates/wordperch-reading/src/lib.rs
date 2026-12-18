//! Reading: progress and checkpoints, statistics, notes, highlights, the notebook and chapter completion; and what
//! the server keeps for a reader on every device (settings, marks, feedback).
//!
//! Each module ports one Kotlin store statement by statement, so both servers read and write the same rows. Every
//! function is synchronous and takes the caller's connection or transaction; failures a reader sees are
//! [`wordperch_accounts::Error::Failure`] codes.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod account;
pub mod archive;
pub mod display;
pub mod edition;
pub mod evidence;
pub mod export;
pub mod feedback;
pub mod forget;
pub mod inbox;
mod inflate;
pub mod marks;
pub mod position;
pub mod prepared;
pub mod remote;
pub mod restore;
pub mod shared;
pub mod stats;
mod text;
mod unzip;
pub mod zip;
