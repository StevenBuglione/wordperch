use serde_json::Value;
use wordperch_core::db::Db;

use crate::Hosts;
use crate::spaces::Shut;
use crate::tasks::wire::{Mode, Obj, Wire};

pub const MOVABLE: [&str; 2] = ["ask", "explain"];
pub const PROJECTS: usize = 50;
pub const BOOKS: usize = 20;
pub const LONGEST_NAME: usize = 80;
pub const LONGEST_GOAL: usize = 200;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Standing {
    #[default]
    Open,
    Private,
    Closed,
}

impl Standing {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Private => "private",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectBook {
    pub id: String,
    pub title: String,
    pub standing: Standing,
}

impl Wire for ProjectBook {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("title", self.title.as_str())
            .put("standing", self.standing.as_str())
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub goal: String,
    pub books: Vec<ProjectBook>,
    pub chats: i64,
    pub updated_at: i64,
}

impl Wire for Project {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("name", self.name.as_str())
            .put("goal", self.goal.as_str())
            .list("books", &self.books, mode)
            .put("chatCount", self.chats)
            .put("updatedAt", self.updated_at)
            .done()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shape {
    pub name: Option<String>,
    pub goal: Option<String>,
    pub books: Option<Vec<(String, String)>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub project: String,
    pub name: String,
    pub chats: i64,
}

impl Wire for Moved {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("project", self.project.as_str())
            .put("name", self.name.as_str())
            .put("chats", self.chats)
            .done()
    }
}

pub trait ProjectsCalls<D: Db, I: Hosts<D>> {
    fn list(db: &D::Conn, reader: &str) -> Result<Vec<Project>, D::Failure>;
    fn one(db: &D::Conn, reader: &str, id: &str) -> Result<Project, D::Failure>;
    fn create(db: &D::Conn, reader: &str, id: &str, shape: &Shape, now: i64) -> Result<(), D::Failure>;
    fn change(db: &D::Conn, reader: &str, id: &str, shape: &Shape, now: i64) -> Result<(), D::Failure>;
    fn chats(db: &D::Conn, reader: &str, id: &str) -> Result<Vec<String>, D::Failure>;
    fn delete(db: &D::Conn, reader: &str, id: &str, now: i64) -> Result<(), D::Failure>;
    fn shut(db: &D::Conn, reader: &str, id: &str, closed: &[String], now: i64) -> Result<Vec<Shut>, D::Failure>;
    fn moved(db: &D::Conn, reader: &str, book: &str) -> Result<Vec<Moved>, D::Failure>;
}
