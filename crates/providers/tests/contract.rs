use wordperch_providers::Providers;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers_api::providers_contract;
use wordperch_store::Sqlite;

providers_contract!(Sqlite, Providers, ReaderProviders::new);
