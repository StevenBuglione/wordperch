#[derive(Clone, PartialEq, Eq)]
pub struct Pending {
    pub id: String,
    pub authorize_url: String,
    pub domain: String,
    pub expires_at: i64,
    pub user_code: Option<String>,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pending(redacted)")
    }
}
