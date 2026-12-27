use crate::Hosts;
use crate::config::Config;
use crate::rules::study::StudyHistory;
use crate::rules::study::StudyPage;
use crate::study::operations::Save;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, Copy)]
pub struct Kept<'a> {
    pub reader: &'a str,
    pub book: &'a str,
    pub edition: &'a str,
    pub language: Language,
}

pub trait StoreCalls<D: Db, I: Hosts<D>> {
    fn load(db: &D::Conn, reader: &str, book: &str, edition: &str) -> Result<StudyHistory, D::Failure>;
    fn quiz_completed<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        session: &str,
        book: &str,
        page: &StudyPage,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn save(db: &D::Conn, reader: &str, book: &str, edition: &str, history: &StudyHistory) -> Result<(), D::Failure>;
    fn save_paragraph<C: Config<D>>(
        db: &D::Conn,
        kept: &Kept<'_>,
        page: &StudyPage,
        selection: &Save,
        previous: Option<&str>,
        now: i64,
    ) -> Result<String, D::Failure>;
}
