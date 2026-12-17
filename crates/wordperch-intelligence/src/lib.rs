//! AI tasks, threads and events, the model catalog, providers, the assistant and voice.
//!
//! So far the reader's no-model Intelligence (M8 slice 1, [`assistant`]): their scope in a book and what X-Ray, the
//! chapter debrief and the recap read from it, the search of their study notes, the assistant's rule-based turns and
//! clearing what they asked.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod assistant;
pub mod openrouter;
