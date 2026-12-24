pub type Ai<S> = <S as crate::Services>::Ai;
pub type AiProviders<S> = <S as crate::Services>::AiProviders;
pub type Tasks<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Tasks;
pub type Handle<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Handle;
pub type Subscription<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Subscription;
pub type Threads<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Threads;
pub type ReaderAccounts<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::ReaderAccounts;
pub type Operations<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Operations;
pub type Ticket<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Ticket;
pub type Cache<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::Cache;
pub type Accounts<S> = <AiProviders<S> as wordperch_providers_api::Hosts<wordperch_store::Sqlite>>::Accounts;
pub type AccountRoute<S> = <AiProviders<S> as wordperch_providers_api::Hosts<wordperch_store::Sqlite>>::AccountRoute;
pub type Choice<S> = <<S as crate::Services>::AiModels as wordperch_intelligence_api::assistant::models::ModelsCalls<
    wordperch_store::Sqlite,
    Ai<S>,
    AiProviders<S>,
>>::Choice;
pub type OpenRouterList<S> = <Ai<S> as wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>>::OpenRouterList;
pub type ReaderProviders<S> =
    <AiProviders<S> as wordperch_providers_api::Hosts<wordperch_store::Sqlite>>::ReaderProviders;
pub type Entry<S> = wordperch_providers_api::accounts::Entry<wordperch_store::Sqlite, AiProviders<S>>;
pub type Gated<'a, S> = wordperch_intelligence_api::gate::Gated<'a, wordperch_store::Sqlite, Ai<S>>;
pub type Talk<S> = wordperch_intelligence_api::voice::session::Talk<wordperch_store::Sqlite, Ai<S>>;
pub type Saves<S> = wordperch_intelligence_api::voice::session::Saves<wordperch_store::Sqlite, Ai<S>>;
pub type SharedAccounts<S> =
    wordperch_intelligence_api::threads::SharedAccounts<wordperch_store::Sqlite, ReaderAccounts<S>>;
pub type Answerer = wordperch_intelligence_api::threads::Answerer<wordperch_store::Sqlite>;
pub type Runner<'a, S> = wordperch_intelligence_api::assistant::models::Runner<'a, wordperch_store::Sqlite, Ai<S>>;
