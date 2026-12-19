use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Summary {
    pub dry_run: bool,
    pub bundle_sha256: String,
    pub create: i32,
    pub merge: i32,
    pub conflict: i32,
    pub protected: i32,
    pub skipped: i32,
    pub unbound: i32,
    #[serde(default)]
    pub unbound_id: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Import<'a> {
    pub audience: &'a str,
    pub dry_run: bool,
    pub operation: Option<&'a str>,
}

pub trait Bundle<D: Db> {
    fn import<R: crate::reading::Reading<D>>(
        db: &D::Conn,
        principal: &str,
        zip: &[u8],
        import: Import<'_>,
        now: i64,
    ) -> Result<Summary, D::Failure>;
}
