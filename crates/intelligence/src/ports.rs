impl wordperch_intelligence_api::Hosts<wordperch_store::Sqlite> for crate::Intelligence {
    type Tasks = crate::tasks::store::Tasks;
    type Handle = crate::tasks::store::Handle;
    type Threads = crate::threads::Threads;
    type ReaderAccounts = crate::threads::ReaderAccounts;
    type Operations = crate::study::operations::Operations;
    type Ticket = crate::study::operations::Ticket;
    type Cache = crate::study::cache::Cache;
    type Accounts = crate::providers::accounts::Accounts;
    type Entry = crate::providers::accounts::Entry;
    type CodexProvider = crate::providers::codex::CodexProvider;
    type AccountRoute = crate::providers::routes::AccountRoute;
    type Choice = crate::assistant::models::Choice;
    type OpenRouterList = crate::catalog::OpenRouterList;
    type ReaderProviders = crate::providers::readers::ReaderProviders;
}
