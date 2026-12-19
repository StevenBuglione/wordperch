#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub model: String,
    pub proof: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Bound<'a> {
    pub session: &'a str,
    pub book: &'a str,
    pub name: &'a str,
    pub edition: &'a str,
    pub href: &'a str,
    pub end: i32,
    pub profile: &'a str,
    pub preferences: i64,
    pub privacy: i64,
}
