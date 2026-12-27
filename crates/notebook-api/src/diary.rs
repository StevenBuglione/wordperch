#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiaryState {
    Open,
    Full,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiaryLine {
    pub text: String,
    pub place: Option<DiaryPlace>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiaryPlace {
    pub edition: String,
    pub section: i32,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiaryEntry {
    pub id: String,
    pub book: String,
    pub title: String,
    pub day: String,
    pub lines: Vec<DiaryLine>,
}

#[derive(Debug, Clone, Copy)]
pub struct DiaryWish<'a> {
    pub page: &'a str,
    pub name: &'a str,
    pub entry: &'a DiaryEntry,
    pub summary: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiaryKept {
    pub id: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diary {
    pub state: DiaryState,
    pub entries: Vec<DiaryKept>,
}
