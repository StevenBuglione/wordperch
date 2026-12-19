use super::date::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerDate {
    pub id: String,
    pub title: String,
    pub starts: Date,
    pub ends: Date,
    pub words: Vec<String>,
}
