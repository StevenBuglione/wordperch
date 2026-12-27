use crate::Hosts;
use crate::config::Config;
use crate::rules::brief::Near;
use crate::rules::catch_up::Since;
use crate::rules::scope::Scope;
use serde_json::{Map, Value};
use wordperch_core::db::Db;
use wordperch_core::utf16;
pub mod acts;
pub mod pictures;
pub mod purpose;
pub mod session;

use purpose::Purpose;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub href: String,
    pub offset: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub id: String,
    pub book: String,
    pub kind: String,
    pub target: String,
    pub undone: bool,
    pub undoable: bool,
}

#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    pub book: Option<String>,
    pub href: String,
    pub offset: i32,
    pub until: Option<i32>,
    pub spoken: bool,
    pub agent: Option<String>,
    pub language: String,
    pub actions: Vec<String>,
    pub numbered: bool,
    pub tracked: bool,
    pub live: bool,
    pub shows: bool,
    pub thinks: bool,
    pub saves: bool,
    pub cards: bool,
    pub thread: Option<String>,
    pub pages: Pages,
    pub purpose: Option<Purpose>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pages {
    pub follows: bool,
    pub page: Option<String>,
    pub block: Option<String>,
}

impl Pages {
    pub fn read(object: &Map<String, Value>, follows: bool) -> Self {
        let named = |name| string(object, name).filter(|id| follows && (1..=64).contains(&id.len()));
        let page = named("page");
        Self {
            follows,
            block: named("block").filter(|_| page.is_some()),
            page,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    Open(Open),
    Denied(&'static str, &'static str),
    Dropped,
}

pub fn passage_words(code: &str) -> &'static str {
    match code {
        "book_private" => "You keep this book private from AI. Change that in the book's AI settings to talk about it.",
        "passage_out_of_reach" => {
            "Talk couldn't find this page in the book. Close the book, open it again and try Talk."
        }
        "ai_thread_not_found" => "This chat can't be found. Start a new one, then try Talk again.",
        purpose::NOTHING_READ => {
            "There's nothing to look back on yet. Read a little of this book first, then try again."
        }
        "book_not_prepared" => "This book isn't ready yet. Open it once, then try Talk again.",
        _ => "This passage can't be talked about here.",
    }
}

pub fn opening(frame: Option<&str>) -> Opening {
    let first = "Open the session with the passage first.";
    let Some(open) = frame.and_then(parse) else {
        return Opening::Denied("invalid_question", first);
    };
    if string(&open, "type").as_deref() != Some("open") {
        return Opening::Denied("invalid_question", first);
    }
    let numbered = open.get("numbered") == Some(&Value::Bool(true));
    let live = numbered && open.get("live") == Some(&Value::Bool(true));
    let saves = live && open.get("saves") == Some(&Value::Bool(true));
    let named = string(&open, "bookId");
    let bookless = live && named.is_none();
    let book = named.filter(|b| (1..=128).contains(&utf16::utf16_len(b)));
    if book.is_none() && !bookless {
        return Opening::Denied("invalid_question", "No book");
    }
    let purpose = match open.get("purpose") {
        None | Some(Value::Null) => None,
        Some(Value::String(code)) => match Purpose::known(code) {
            Some(purpose) => Some(purpose),
            None => return Opening::Denied("voice_purpose_unknown", purpose::UNKNOWN),
        },
        Some(_) => return Opening::Denied("voice_purpose_unknown", purpose::UNKNOWN),
    };
    if purpose.is_some() && (!live || book.is_none()) {
        return Opening::Denied("invalid_question", purpose::NO_BOOK);
    }
    let offset = match open.get("offset") {
        None => -1,
        Some(Value::Object(_) | Value::Array(_)) => return Opening::Dropped,
        Some(value) => primitive(Some(value)).and_then(|v| int_or_null(&v)).unwrap_or(-1),
    };
    Opening::Open(Open {
        book,
        href: string(&open, "href").unwrap_or_default(),
        offset,
        until: whole(&open, "until"),
        spoken: string(&open, "replies").as_deref() != Some("text"),
        agent: short(string(&open, "agent")),
        language: short(string(&open, "language")).unwrap_or_default(),
        actions: listed(open.get("actions")),
        numbered,
        purpose,
        tracked: open.get("tracked") == Some(&Value::Bool(true)),
        live,
        shows: live && open.get("shows") == Some(&Value::Bool(true)),
        thinks: live && open.get("thinks") == Some(&Value::Bool(true)),
        saves,
        cards: live && open.get("cards") == Some(&Value::Bool(true)),
        pages: Pages::read(&open, live && open.get("pages") == Some(&Value::Bool(true))),
        thread: string(&open, "thread").filter(|id| saves && (1..=64).contains(&id.len())),
    })
}

pub fn whole(object: &Map<String, Value>, name: &str) -> Option<i32> {
    object.get(name)?.as_i64().and_then(|n| i32::try_from(n).ok())
}

fn short(text: Option<String>) -> Option<String> {
    text.filter(|text| (1..=MAX_NAME).contains(&text.len()))
}

fn listed(list: Option<&Value>) -> Vec<String> {
    let names = list.and_then(Value::as_array).into_iter().flatten();
    names
        .filter_map(|name| name.as_str().map(str::to_owned))
        .take(MAX_ACTIONS)
        .collect()
}

pub fn place_valid(href: &str, offset: i32) -> bool {
    (1..=MAX_HREF).contains(&utf16::utf16_len(href)) && (0..=MAX_OFFSET).contains(&offset)
}

pub fn parse(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

fn primitive(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

pub fn string(object: &Map<String, Value>, name: &str) -> Option<String> {
    primitive(object.get(name))
}

pub fn int_or_null(content: &str) -> Option<i32> {
    let digits = content.strip_prefix('-').unwrap_or(content);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    content.parse::<i64>().ok().and_then(|n| i32::try_from(n).ok())
}

const MAX_NAME: usize = 200;
const MAX_ACTIONS: usize = 10;

pub const MAX_HREF: usize = 512;

pub const MAX_OFFSET: i32 = 50_000_000;

pub trait VoiceCalls<D: Db, I: Hosts<D>> {
    fn passage<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        href: &str,
        offset: i32,
    ) -> Result<String, D::Failure>;
    fn near<C: Config<D>>(
        db: &D::Conn,
        edition: &str,
        href: &str,
        offset: i32,
        scope: &Scope,
    ) -> Result<Option<Near>, D::Failure>;
    fn since<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        place: &Place,
        scope: &Scope,
    ) -> Result<Since, D::Failure>;
    fn starts<C: Config<D>>(db: &D::Conn, reader: &str, book: &str) -> Result<bool, D::Failure>;
    fn ahead<C: Config<D>>(db: &D::Conn, reader: &str, edition: &str) -> Result<session::Ahead, D::Failure>;
    fn sketches(loads: pictures::Loads) -> std::sync::Arc<dyn pictures::Sketches>;
    fn receipt(db: &D::Conn, reader: &str, id: &str, now: i64) -> Result<Receipt, D::Failure>;
    fn undo<C: Config<D>>(db: &D::Conn, reader: &str, id: &str, now: i64) -> Result<Receipt, D::Failure>;
}

pub const NONE: &str = "No voice is set up on this server. The owner can add one in Admin, AI and X-Ray.";
pub const OFF: &str = "You turned Talk off. Turn it on in Settings, Voice and chats.";
pub const AI_OFF: &str = "AI is turned off for you on this server. Its owner can turn it on for you.";
pub const SIGN_IN: &str = "Sign in to WordPerch, then try Talk again.";
pub const NO_SUCH_AGENT: &str = "That voice isn't available any more. Choose another one.";

pub fn agree(name: &str, destination: &str) -> String {
    format!("To talk with {name}, open Talk in the latest WordPerch and agree to send your voice to {destination}.")
}
