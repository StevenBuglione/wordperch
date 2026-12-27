use crate::accounts::Accounts;
use crate::accounts::Entry;
use crate::routes::AccountRoute;
use std::sync::Arc;
use wordperch_providers_api::accounts::Asked;
use wordperch_providers_api::accounts::OwnerVoice;
use wordperch_providers_api::accounts::Unresolved;
use wordperch_voice_api::VoiceAgent;

impl wordperch_providers_api::accounts::Accounts<wordperch_store::Sqlite, crate::Providers> for Accounts {
    #[inline]
    async fn voices(&self) -> Vec<Arc<dyn VoiceAgent>> {
        Accounts::voices(self).await
    }
    #[inline]
    fn owner_voices(&self) -> wordperch_store::Result<Vec<OwnerVoice>> {
        Accounts::owner_voices(self)
    }
    #[inline]
    async fn waiting_owner_voices(&self, reader: &str, owns: bool) -> wordperch_store::Result<Vec<OwnerVoice>> {
        Accounts::waiting_owner_voices(self, reader, owns).await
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
    fn question(&self, id: &str, reader: &str, owner: bool) -> wordperch_store::Result<Option<Asked>> {
        Accounts::question(self, id, reader, owner)
    }
    #[inline]
    fn answer_question(
        &self,
        id: &str,
        reader: &str,
        owner: bool,
        version: &str,
        choice: bool,
    ) -> wordperch_store::Result<()> {
        Accounts::answer_question(self, id, reader, owner, version, choice)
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
    #[inline]
    fn unresolved(&self, reader: &str) -> wordperch_store::Result<Vec<Unresolved>> {
        Accounts::unresolved(self, reader)
    }
    #[inline]
    fn settle(&self, reader: &str, id: &str) -> wordperch_store::Result<()> {
        Accounts::settle(self, reader, id)
    }
}
