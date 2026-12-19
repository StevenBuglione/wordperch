use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub code: String,
    pub expires_at: i64,
}

pub trait Invitations<D: Db> {
    fn invite(
        tx: &D::Tx<'_>,
        owner_session: Option<&str>,
        connection: &str,
        name: &str,
        now: i64,
    ) -> Result<Invitation, D::Failure>;
}
