use super::date::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerDate {
    pub id: String,
    pub title: String,
    pub starts: Date,
    pub ends: Date,
    pub words: Vec<String>,
    pub yearly: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DateDraft<'a> {
    pub title: &'a str,
    pub starts: Date,
    pub ends: Date,
    pub words: Option<&'a [String]>,
    pub yearly: bool,
}
