//! AI tasks, threads and events, the model catalog, providers, the assistant and voice.
//!
//! So far the reader's no-model Intelligence (M8 slice 1, [`assistant`]): their scope in a book and what X-Ray, the
//! chapter debrief and the recap read from it, the search of their study notes, the assistant's rule-based turns and
//! clearing what they asked; and (slice 7a) the AI task store and its stream ([`tasks`]), saved conversations
//! ([`threads`]), the chat's model menu ([`catalog`]), the reader's model settings ([`preferences`]) and the checks
//! and receipt of every model call ([`gate`]). Slice 2 adds the settings and accounts that run nothing: receipts and
//! totals ([`usage`], [`generation`]), consents ([`consents`]), agent tokens ([`agent_tokens`]) and the owner's
//! choices ([`settings`]). Slice 8 adds Talk, the operator's ChatGPT voice about one passage ([`voice`]).

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod agent_tokens;
pub mod assistant;
pub mod catalog;
pub mod consents;
pub mod gate;
pub mod generation;
pub mod openrouter;
pub mod preferences;
pub mod providers;
pub mod settings;
pub mod study;
pub mod tasks;
pub mod threads;
pub mod usage;
pub mod voice;
