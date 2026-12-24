#[cfg(feature = "contract")]
pub mod contract;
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
pub mod spaces;
pub mod study;
pub mod tasks;
pub mod threads;
pub mod usage;
pub mod voice;

pub trait Hosts<D: wordperch_core::db::Db>: Sized + Send + Sync + 'static {
    type Tasks: tasks::store::Tasks<D, Self>;
    type Handle: tasks::store::Handle<D, Self>;
    type Threads: threads::Threads<D, Self>;
    type ReaderAccounts: threads::ReaderAccounts<D, Self>;
    type Operations: study::operations::Operations<D, Self>;
    type Ticket: study::operations::Ticket<D, Self>;
    type Cache: study::cache::Cache<D, Self>;
    type Accounts: providers::accounts::Accounts<D, Self>;
    type CodexProvider: providers::codex::CodexProvider<D, Self>;
    type AccountRoute: providers::routes::AccountRoute<D, Self> + gate::Account<D, Self>;
    type Choice: assistant::models::Choice<D, Self>;
    type OpenRouterList: catalog::OpenRouterList<D, Self>;
    type ReaderProviders: providers::readers::ReaderProviders<D, Self>;
    type Subscription: tasks::store::Subscription<D, Self>;
}
