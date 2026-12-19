use workspace_hack as _;

pub mod agent_tokens;
pub mod assistant;
pub mod catalog;
pub mod config;
pub mod consents;
pub mod gate;
pub mod generation;
pub mod openrouter;
pub mod preferences;
pub mod providers;
pub mod rules;
pub mod settings;
pub mod study;
pub mod tasks;
pub mod threads;
pub mod usage;
pub mod voice;

pub trait Hosts<D: wordperch_core::db::Db>: Sized + Send + Sync + 'static {
    type Tasks: Send + Sync + std::fmt::Debug + 'static;
    type Handle: Send + Sync + std::fmt::Debug + 'static;
    type Threads: Send + Sync + std::fmt::Debug + 'static;
    type ReaderAccounts: Send + Sync + std::fmt::Debug + 'static;
    type Operations: Send + Sync + std::fmt::Debug + 'static;
    type Ticket: Send + Sync + std::fmt::Debug + 'static;
    type Cache: Send + Sync + std::fmt::Debug + 'static;
    type Accounts: Send + Sync + std::fmt::Debug + 'static;
    type Entry: Send + Sync + std::fmt::Debug + 'static;
    type CodexProvider: Send + Sync + std::fmt::Debug + 'static;
    type AccountRoute: Send + Sync + std::fmt::Debug + 'static;
    type Choice: Send + Sync + std::fmt::Debug + 'static;
    type OpenRouterList: Send + Sync + std::fmt::Debug + 'static;
    type ReaderProviders: Send + Sync + std::fmt::Debug + 'static;
    type Subscription: Send + Sync + std::fmt::Debug + 'static;
}
