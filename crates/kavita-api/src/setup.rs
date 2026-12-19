#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub install_id: Option<String>,
    pub version: String,
    pub administrator: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub libraries: Vec<String>,
    pub books: i32,
    pub titles: Vec<String>,
}
