#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recall {
    pub book: Option<String>,
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recalled {
    pub page: String,
    pub title: String,
    pub block: String,
    pub text: String,
    pub by_reader: bool,
    pub book: Option<String>,
    pub chapter: Option<i64>,
    pub rests_on: Vec<String>,
}
