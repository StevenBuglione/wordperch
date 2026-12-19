use serde_json::Map;
use serde_json::Value;

pub type Object = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logout {
    pub issuer: String,
    pub subject: Option<String>,
    pub sid: Option<String>,
    pub jti: String,
    pub expires_at: i64,
}
