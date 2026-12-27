mod agent_tokens;
mod assistant_asking;
mod assistant_history;
mod assistant_models;
mod assistant_offer;
mod assistant_scope;
mod assistant_turns;
mod catalog;
mod consents;
mod gate_ledger;
mod preferences;
mod projects;
mod returning;
mod settings;
mod spaces;
mod study_cache;
mod study_model;
mod study_operations;
mod study_settings;
mod study_store;
mod tasks_store;
mod threads;
mod usage;
mod voice;
mod voice_session;

impl wordperch_intelligence_api::Hosts<wordperch_store::Sqlite> for crate::Intelligence {
    type Tasks = crate::tasks::store::Tasks;
    type Handle = crate::tasks::store::Handle;
    type Threads = crate::threads::Threads;
    type ReaderAccounts = crate::threads::ReaderAccounts;
    type Operations = crate::study::operations::Operations;
    type Ticket = crate::study::operations::Ticket;
    type Cache = crate::study::cache::Cache;
    type OpenRouterList = crate::catalog::OpenRouterList;
    type Subscription = crate::tasks::store::Subscription;
}
