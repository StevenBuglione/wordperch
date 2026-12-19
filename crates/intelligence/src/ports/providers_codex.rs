use crate::providers::codex::CodexProvider;

impl wordperch_intelligence_api::providers::codex::CodexProvider<wordperch_store::Sqlite, crate::Intelligence>
    for CodexProvider
{
    #[inline]
    fn models(&self, reader: &str) -> Vec<(String, String)> {
        CodexProvider::models(self, reader)
    }
}
