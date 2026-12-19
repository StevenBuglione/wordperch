use crate::rules::study::StudyDraft;
use crate::study::cache::Cache;

impl wordperch_intelligence_api::study::cache::Cache<wordperch_store::Sqlite, crate::Intelligence> for Cache {
    #[inline]
    fn get(&self, key: &str) -> Option<StudyDraft> {
        Cache::get(self, key)
    }
    #[inline]
    fn put(&self, key: &str, reader: &str, book: &str, draft: StudyDraft) {
        Cache::put(self, key, reader, book, draft);
    }
    #[inline]
    fn forget(&self, reader: &str, book: Option<&str>) {
        Cache::forget(self, reader, book);
    }
}
