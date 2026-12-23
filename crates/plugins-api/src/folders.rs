use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lent {
    pub root: PathBuf,
    pub never: Vec<PathBuf>,
}

pub const MOST_FOLDERS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: String,
    pub directory: String,
    pub ready: u32,
    pub waiting: u32,
    pub unreadable: u32,
    pub looked_at: Option<i64>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview {
    pub label: String,
    pub help: String,
    pub folders: Vec<Folder>,
    pub available: Vec<String>,
    pub reachable: bool,
}
