use crate::library::Caller;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Reader,
    Owner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewSlot {
    Home,
    BookDetail,
    Settings,
    Reader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Local,
    Remote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookQuery {
    pub title: String,
    pub authors: Vec<String>,
    pub isbn: Option<String>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub method: Method,
    pub path: String,
    pub access: Access,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub id: String,
    pub slot: ViewSlot,
    pub access: Access,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub id: String,
    pub label: String,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataSource {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingAssistant {
    pub id: String,
    pub model: String,
    pub destination: Destination,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub name: String,
    pub every_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contributions {
    pub endpoints: Vec<Endpoint>,
    pub views: Vec<View>,
    pub hooks: Vec<Hook>,
    pub metadata_sources: Vec<MetadataSource>,
    pub reading_assistants: Vec<ReadingAssistant>,
    pub schedules: Vec<Schedule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub caller: Caller,
    pub path_parameters: Vec<(String, String)>,
    pub query: Vec<(String, Vec<String>)>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewRequest {
    pub caller: Caller,
    pub book: Option<BookQuery>,
    pub book_id: Option<String>,
    pub href: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewAction {
    pub action: String,
    pub request: ViewRequest,
    pub on: Option<bool>,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataCandidate {
    pub reference: String,
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub description: Option<String>,
    pub first_published_year: Option<i32>,
    pub subjects: Vec<String>,
    pub isbn13: Option<String>,
    pub page_count: Option<i32>,
    pub link: Option<String>,
}
