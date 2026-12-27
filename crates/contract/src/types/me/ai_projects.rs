use serde::{Deserialize, Serialize};

use crate::types::{AiKnown, AiThread};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "A few books and the chats about them that share what they learn (#324). Only its reader sees it."
)]
pub struct AiProject {
    pub id: String,
    pub name: String,
    #[wire(description = "What the reader wants from it, in one sentence; empty when they wrote none.")]
    pub goal: String,
    #[wire(description = "In the reader's order.")]
    pub books: Vec<AiProjectBook>,
    pub chat_count: i64,
    #[wire(
        format = "int64",
        description = "Epoch milliseconds: the newest change to it or to one of its chats."
    )]
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiProjectBook {
    pub id: String,
    pub title: String,
    #[wire(
        description = "open; private when the reader keeps the book from AI; closed when they can't open it any more. Nothing from a private or closed book is used in the project. In a list, closed is as last found."
    )]
    pub standing: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiProjects {
    #[wire(description = "Newest used first, at most 50.")]
    pub projects: Vec<AiProject>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NewAiProject {
    #[wire(description = "Up to 80 characters.")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable, description = "Up to 200 characters.")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable, description = "Up to 20 books the reader may open.")]
    pub books: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiProjectChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable, description = "Empty takes the goal away.")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        nullable,
        description = "The whole list in its new order. The chats about a book left out go back to that book's page, and what the project learned from it is forgotten."
    )]
    pub books: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "One project's page, as of the reader's place in each of its books. What is past any of those places is left out and only counted."
)]
pub struct AiProjectSpace {
    pub project: AiProject,
    #[wire(description = "false when AI is off for this reader; known is then empty.")]
    pub ai: bool,
    #[wire(description = "Up to 50 chats, pinned first, then the most recently used. Archived chats aren't here.")]
    pub chats: Vec<AiThread>,
    pub chat_count: i64,
    #[wire(description = "Chats that wait until the reader gets further in one of the books.")]
    pub later_chats: i64,
    pub archived_chats: i64,
    #[wire(description = "What its chats have settled, newest first.")]
    pub known: Vec<AiKnown>,
    #[wire(description = "Items that wait until the reader gets further in one of the books.")]
    pub later_known: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Chats about a book that are in a project now, and so aren't on the book's own page.")]
pub struct AiMovedChats {
    pub project: String,
    #[wire(description = "The project's name.")]
    pub name: String,
    pub chats: i64,
}
