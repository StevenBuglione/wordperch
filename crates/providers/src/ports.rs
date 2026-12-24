mod accounts;
mod codex;
mod readers;
mod routes;

impl wordperch_providers_api::Hosts<wordperch_store::Sqlite> for crate::Providers {
    type Accounts = crate::accounts::Accounts;
    type AccountRoute = crate::routes::AccountRoute;
    type CodexProvider = crate::codex::CodexProvider;
    type ReaderProviders = crate::readers::ReaderProviders;
}
