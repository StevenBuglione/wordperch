use crate::providers::accounts::Accounts;
use crate::providers::accounts::Entry;
use crate::providers::routes::AccountRoute;
use std::sync::Arc;
use wordperch_intelligence_api::providers::accounts::OwnerVoice;
use wordperch_voice_api::VoiceAgent;

impl wordperch_intelligence_api::providers::accounts::Accounts<wordperch_store::Sqlite, crate::Intelligence>
    for Accounts
{
    #[inline]
    async fn voices(&self) -> Vec<Arc<dyn VoiceAgent>> {
        Accounts::voices(self).await
    }
    #[inline]
    fn owner_voices(&self) -> wordperch_store::Result<Vec<OwnerVoice>> {
        Accounts::owner_voices(self)
    }
    #[inline]
    fn allow_owner_voice(&self, id: &str, reader: &str, agreed: &str) -> wordperch_store::Result<()> {
        Accounts::allow_owner_voice(self, id, reader, agreed)
    }
    #[inline]
    fn end_owner_voice(&self, id: &str) -> wordperch_store::Result<()> {
        Accounts::end_owner_voice(self, id)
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
