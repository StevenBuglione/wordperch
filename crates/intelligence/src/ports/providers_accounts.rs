use crate::providers::accounts::Accounts;
use crate::providers::accounts::Entry;
use crate::providers::routes::AccountRoute;
use std::sync::Arc;
use wordperch_voice_api::VoiceAgent;

impl wordperch_intelligence_api::providers::accounts::Accounts<wordperch_store::Sqlite, crate::Intelligence>
    for Accounts
{
    #[inline]
    async fn voices(&self) -> Vec<Arc<dyn VoiceAgent>> {
        match Accounts::voice(self) {
            Some(provider) => vec![Arc::new(provider.voice().await)],
            None => Vec::new(),
        }
    }
    #[inline]
    fn entries(&self) -> wordperch_store::Result<Vec<Entry>> {
        Accounts::entries(self)
    }
    #[inline]
    fn routes(&self) -> wordperch_store::Result<Vec<Arc<AccountRoute>>> {
        Accounts::routes(self)
    }
    #[inline]
    fn get(&self, id: &str) -> wordperch_store::Result<Entry> {
        Accounts::get(self, id)
    }
}
