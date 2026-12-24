use crate::providers::codex::CodexProvider;

impl wordperch_intelligence_api::providers::codex::CodexProvider<wordperch_store::Sqlite, crate::Intelligence>
    for CodexProvider
{
    #[inline]
    fn status<'a>(
        &'a self,
        reader: &'a str,
    ) -> impl Future<Output = Result<crate::providers::AccountStatus, crate::providers::Failure>> + Send + 'a {
        crate::providers::AccountProvider::status(self, reader)
    }
    #[inline]
    fn models(&self, reader: &str) -> Vec<(String, String)> {
        CodexProvider::models(self, reader)
    }
}
