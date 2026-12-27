use std::fmt;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use wordperch_address_api::Reach;

use crate::answer::Note;
use crate::problem::Problem;
use crate::request::Bundle;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Books {
    Folder(PathBuf),
    Later,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Tailscale {
    #[schemars(description = "Only devices signed in to the same Tailscale account reach the server.")]
    MyDevices,
    #[schemars(description = "Anyone on the internet can reach the sign-in page. Phones need no other app.")]
    Family,
    #[schemars(description = "No address through Tailscale.")]
    Off,
}

impl Tailscale {
    pub fn reach(self) -> Option<Reach> {
        match self {
            Self::MyDevices => Some(Reach::Private),
            Self::Family => Some(Reach::Public),
            Self::Off => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Setup {
    pub bundle: Option<Bundle>,
    pub releases: Option<String>,
    pub key: Option<PathBuf>,
    pub port: Option<u16>,
    pub address: Option<String>,
    pub tailscale: Option<Tailscale>,
    pub books: Option<Books>,
    pub look_in: Option<PathBuf>,
    pub waits: bool,
    pub watched: bool,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetupFile {
    #[schemars(description = "The bundle to install. A path that isn't absolute starts at this file's folder.")]
    pub file: Option<PathBuf>,
    #[schemars(
        description = "Where to take the release from, for a mirror or your own builds. Without it or a bundle, WordPerch's own releases are used."
    )]
    pub releases: Option<String>,
    #[serde(default)]
    #[schemars(description = "Accept a bundle nobody signed. Only for one you built or whose source you trust.")]
    pub unsigned: bool,
    #[schemars(description = "Another cosign public key to trust.")]
    pub key: Option<PathBuf>,
    #[schemars(range(min = 1024))]
    pub port: Option<u16>,
    #[schemars(description = "The secure address people will use, such as https://books.example.com.")]
    pub address: Option<String>,
    #[schemars(
        description = "Make a secure address with the person's own Tailscale account. Ask them who will use it. Their choice accepts the terms of Let's Encrypt."
    )]
    pub tailscale: Option<Tailscale>,
    #[schemars(description = "A folder on this computer that holds books. WordPerch only reads it.")]
    pub books: Option<PathBuf>,
    #[serde(default)]
    #[schemars(description = "Set up without books for now.")]
    pub books_later: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Server,
    Address,
    Books,
    Owner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PartState {
    Done,
    #[schemars(description = "Only with --dry-run: what setup would do.")]
    Planned,
    #[schemars(description = "Setup isn't finished without it.")]
    Waiting,
    #[schemars(description = "It can be done at any time. The server works without it.")]
    Later,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PartFound {
    pub part: Part,
    pub state: PartState,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Need {
    #[schemars(description = "Why only a person can do this, in words to show them.")]
    pub reason: String,
    #[schemars(
        description = "What the person opens. While holdsCode is true, whoever opens it first owns the server: show it to nobody else and never log or save it."
    )]
    pub link: String,
    pub holds_code: bool,
    #[schemars(description = "When the link stops working, in Unix seconds.")]
    pub expires_at: Option<i64>,
    #[schemars(description = "Whether the phone app can read the link. If not, it opens in a browser.")]
    pub phone: bool,
    #[schemars(
        description = "The link as a QR code in lines of text, only for a terminal. Elsewhere the lines can stand apart, and many readers then fail. Missing when a phone can't open the link."
    )]
    pub qr: Option<String>,
    #[schemars(
        description = "A PNG file on this computer with the same QR code, for a chat that shows pictures. It holds the link, so the rules for the link apply. It is removed when the person has finished or the link stops working. Missing when it couldn't be kept privately for that long."
    )]
    pub qr_picture: Option<String>,
    #[schemars(description = "What the person can type in the app instead of opening the link.")]
    pub code: Option<String>,
}

impl fmt::Debug for Need {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Need")
            .field("reason", &self.reason)
            .field("holds_code", &self.holds_code)
            .field("expires_at", &self.expires_at)
            .field("phone", &self.phone)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BooksFound {
    pub folder: String,
    pub books: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Shelves {
    #[schemars(description = "Folders with books in this person's home, the fullest first.")]
    pub folders: Vec<BooksFound>,
    #[schemars(description = "The address of a Kavita library that answers. A person connects it in the app.")]
    pub kavita: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetupState {
    pub folder: String,
    pub address: Option<String>,
    #[schemars(description = "Whether people can sign in and read. If not, run the same command again to continue.")]
    pub finished: bool,
    pub parts: Vec<PartFound>,
    #[schemars(description = "What a person has to do now, if anything.")]
    pub person: Option<Need>,
    #[schemars(description = "What setup found while no books are chosen yet.")]
    pub shelves: Option<Shelves>,
    pub notes: Vec<Note>,
}

impl SetupState {
    pub fn is_real(&self) -> bool {
        self.parts.iter().all(|part| part.state != PartState::Planned)
    }
}

pub trait Guide: crate::Watch {
    fn needs(&self, need: &Need);
    fn tailscale(&self) -> Option<Tailscale>;
    fn books(&self, found: &Shelves) -> Option<Books>;
}

impl Guide for () {
    fn needs(&self, _: &Need) {}

    fn tailscale(&self) -> Option<Tailscale> {
        None
    }

    fn books(&self, _: &Shelves) -> Option<Books> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LibraryState {
    Connected,
    Later,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupFacts {
    pub owner: bool,
    pub account: bool,
    pub library: LibraryState,
    pub code_until: Option<i64>,
}

impl SetupFacts {
    pub fn is_done(&self) -> bool {
        self.owner && self.account && self.library != LibraryState::Missing
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BooksAnswer {
    Added {
        name: String,
        books: usize,
        #[serde(default)]
        audiobooks: bool,
    },
    Already {
        name: String,
    },
    Refused(Problem),
}
