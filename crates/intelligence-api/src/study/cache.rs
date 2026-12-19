use crate::Hosts;
use crate::rules::study::StudyDraft;
use wordperch_core::db::Db;

pub trait Cache<D: Db, I: Hosts<D>>: Default + Send + Sync + Sized + std::fmt::Debug + 'static {
    fn get(&self, key: &str) -> Option<StudyDraft>;
    fn put(&self, key: &str, reader: &str, book: &str, draft: StudyDraft);
    fn forget(&self, reader: &str, book: Option<&str>);
}
