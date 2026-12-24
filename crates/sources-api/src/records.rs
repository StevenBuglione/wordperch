use serde::{Deserialize, Serialize};

pub const RECORD_SHAPE: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identifier {
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Work,
    Edition,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookIdentifier {
    pub kind: String,
    pub value: String,
    pub level: Level,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Credit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence_link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditedText {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default)]
    pub credit: Credit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureLink {
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default)]
    pub credit: Credit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum FactValue {
    Text(String),
    Number(f64),
    Date(String),
    Link(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub label: String,
    pub values: Vec<FactValue>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KnownWork {
    pub title: String,
    pub identifiers: Vec<Identifier>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersonRecord {
    pub id: String,
    pub names: Vec<String>,
    pub sort_name: Option<String>,
    pub link: Option<String>,
    pub identifiers: Vec<Identifier>,
    pub works: Vec<KnownWork>,
    pub born: Option<String>,
    pub died: Option<String>,
    pub biographies: Vec<CreditedText>,
    pub portrait: Option<PictureLink>,
    pub facts: Vec<Fact>,
}

fn year(text: Option<&str>) -> Option<i64> {
    let text = text?;
    let (sign, digits) = text.strip_prefix('-').map_or((1, text), |rest| (-1, rest));
    digits.split('-').next()?.parse::<i64>().ok().map(|year| sign * year)
}

impl PersonRecord {
    pub fn years(&self) -> (Option<i64>, Option<i64>) {
        (year(self.born.as_deref()), year(self.died.as_deref()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Contributor {
    pub name: String,
    pub role: Option<String>,
    pub identifiers: Vec<Identifier>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SeriesPlace {
    pub name: String,
    pub number: Option<String>,
    pub identifiers: Vec<Identifier>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BookRecord {
    pub id: String,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub link: Option<String>,
    pub credit: Credit,
    pub identifiers: Vec<BookIdentifier>,
    pub authors: Vec<Contributor>,
    pub series: Vec<SeriesPlace>,
    pub description: Option<CreditedText>,
    pub published: Option<String>,
    pub first_published: Option<i32>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub pages: Option<u32>,
    pub subjects: Vec<String>,
    pub covers: Vec<PictureLink>,
    pub facts: Vec<Fact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonLookup {
    pub identifier: Identifier,
    pub languages: Vec<String>,
    pub otherwise: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonQuery {
    pub names: Vec<String>,
    pub works: Vec<KnownWork>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookQuery {
    pub title: String,
    pub authors: Vec<String>,
    pub language: Option<String>,
    pub published: Option<String>,
    pub series: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    ReadPerson(PersonLookup),
    FindPeople(PersonQuery),
    ReadBook(Identifier),
    FindBooks(BookQuery),
}
