use crate::codex::CodexProvider;

impl wordperch_providers_api::codex::CodexProvider<wordperch_store::Sqlite, crate::Providers> for CodexProvider {
    #[inline]
    fn status<'a>(
        &'a self,
        reader: &'a str,
    ) -> impl Future<Output = Result<crate::AccountStatus, crate::Failure>> + Send + 'a {
        crate::AccountProvider::status(self, reader)
    }
    #[inline]
    fn models(&self, reader: &str) -> Vec<(String, String)> {
        CodexProvider::models(self, reader)
    }
}
