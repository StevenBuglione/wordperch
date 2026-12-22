use crate::providers::accounts::Accounts;
use crate::providers::accounts::Entry;
use crate::providers::codex::CodexProvider;
use crate::providers::routes::AccountRoute;
use std::sync::Arc;
use wordperch_voice_api::VoiceAgent;

impl wordperch_intelligence_api::providers::accounts::Accounts<wordperch_store::Sqlite, crate::Intelligence>
    for Accounts
{
    #[inline]
    fn voices(&self) -> Vec<Arc<dyn VoiceAgent>> {
        let talks = |provider: &CodexProvider| -> Arc<dyn VoiceAgent> { Arc::new(provider.voice()) };
        Accounts::voice(self).map(talks).into_iter().collect()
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
