use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSearchHit {
    pub note_id: String,
    pub edition_id: String,
    pub href: String,
    pub question: String,
    pub quote: String,
    pub reflection: String,
    pub revision: i32,
}

pub trait Search<D: Db> {
    fn search_notes<R: crate::reading::Reading<D>>(
        db: &D::Conn,
        principal: &str,
        query: &str,
        editions: Option<&[String]>,
    ) -> Result<Vec<NoteSearchHit>, D::Failure>;
}
