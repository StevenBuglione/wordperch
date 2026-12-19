use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub field_key: String,
    pub audience: String,
    pub revision: i32,
    pub origin: String,
    pub value_text: String,
    pub quote: String,
    pub quote_href: String,
    pub quote_start: i32,
    pub quote_end: i32,
    pub max_input_spine_index: i32,
    pub max_input_href: String,
    pub max_input_end_utf16: i32,
    pub language: String,
    pub recipe: String,
    pub provider_profile: String,
    pub protected: bool,
    pub review_state: String,
    pub pending_candidate_revision: Option<i32>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Projection {
    pub edition_id: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edit {
    #[serde(default = "private", skip_serializing_if = "is_private")]
    pub audience: String,
    pub expected_revision: i32,
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept_candidate_revision: Option<i32>,
}

pub fn private() -> String {
    "private".into()
}

pub fn is_private(audience: &String) -> bool {
    audience == "private"
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Export {
    pub edition_id: String,
    #[serde(default = "filtered")]
    pub mode: String,
    #[serde(default = "private")]
    pub audience: String,
    #[serde(default)]
    pub reveal_spoilers: bool,
}

pub fn filtered() -> String {
    "filtered".into()
}

pub trait Enrichments<D: Db> {
    fn read<R: crate::reading::Reading<D>>(
        db: &D::Conn,
        principal: &str,
        edition: &str,
        reveal_all: bool,
    ) -> Result<Projection, D::Failure>;
    fn edit(
        db: &D::Conn,
        principal: &str,
        edition: &str,
        key: &str,
        edit: &Edit,
        now: i64,
    ) -> Result<Field, D::Failure>;
    fn export<R: crate::reading::Reading<D>>(
        db: &D::Conn,
        principal: &str,
        request: &Export,
    ) -> Result<Vec<u8>, D::Failure>;
}
