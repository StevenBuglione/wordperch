use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Wired;

impl wordperch_http::Services for Wired {
    type Jobs = wordperch_jobs::Jobs;
    type Study = wordperch_study::Study;
    type StudyBundle = wordperch_study::Study;
    type StudyEnrichments = wordperch_study::Study;
    type StudyGrants = wordperch_study::Study;
    type StudyJobs = wordperch_study::Study;
    type StudyMetadata = wordperch_study::Study;
    type StudyNotes = wordperch_study::Study;
    type StudySearch = wordperch_study::Study;
    type Accounts = wordperch_accounts::Accounts;
    type AccountsDisplay = wordperch_accounts::Accounts;
    type AccountsHousehold = wordperch_accounts::Accounts;
    type AccountsIdentity = wordperch_accounts::Accounts;
    type AccountsInvitations = wordperch_accounts::Accounts;
    type AccountsKavita = wordperch_accounts::Accounts;
    type AccountsKeys = wordperch_accounts::Accounts;
    type AccountsOidcSignIn = wordperch_accounts::Accounts;
    type AccountsOwner = wordperch_accounts::Accounts;
    type AccountsOwnerReaders = wordperch_accounts::Accounts;
    type AccountsPermissions = wordperch_accounts::Accounts;
    type AccountsProviderSessions = wordperch_accounts::Accounts;
    type AccountsReader = wordperch_accounts::Accounts;
    type AccountsReadingApps = wordperch_accounts::Accounts;
    type AccountsUpstream = wordperch_accounts::Accounts;
    type AccountsVault = wordperch_accounts::Accounts;
    type AccountsOidc = wordperch_accounts::oidc::Client;
}
