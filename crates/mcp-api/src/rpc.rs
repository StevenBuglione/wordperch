use crate::json::Json;
use crate::json::Parsed;
use crate::tools::{Offers, Tool};
use wordperch_core::db::Db;

pub const REALM: &str = "Bearer realm=\"WordPerch agents\"";

pub const MAX_BODY: usize = 64 * 1024;

pub const SERVER_VERSION: &str = include_str!("../../../VERSION");

pub const POST_ONLY: &str = r#"{"error":"WordPerch's MCP server answers POST only."}"#;

pub const CROSS_SITE: &str = r#"{"error":"Cross-site requests aren't accepted."}"#;

pub const UNAUTHORIZED: &str = r#"{"error":"Use an agent token from WordPerch's Settings as a Bearer token."}"#;

pub const AI_OFF: &str =
    r#"{"error":"permission_denied","message":"The server's owner has turned AI off for this reader."}"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Option<String>,
}

impl Reply {
    pub const fn new(status: u16, body: String) -> Self {
        Self {
            status,
            body: Some(body),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller<'a> {
    Agent { allow_changes: bool },
    Turn { offers: Offers, live: &'a [Tool] },
}

#[derive(Debug)]
pub struct Call {
    pub id: Result<String, String>,
    pub tool: Tool,
    pub arguments: Vec<(String, Json)>,
}

#[derive(Debug)]
pub enum Outcome {
    Reply(Reply),
    Call(Call),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bad {
    Arguments(String),
}

#[derive(Debug)]
pub struct Arguments<'a> {
    pub values: &'a [(String, Json)],
}

impl<'a> Arguments<'a> {
    pub fn new(values: &'a [(String, Json)], tool: &Tool) -> Result<Self, Bad> {
        let allowed = tool.properties();
        if let Some((name, _)) = values.iter().find(|(k, _)| !allowed.contains(&k.as_str())) {
            return Err(Bad::Arguments(format!("Unknown argument: {name}")));
        }
        Ok(Self { values })
    }

    pub fn get(&self, name: &str) -> Option<&'a Json> {
        self.values
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
            .filter(|v| !matches!(v, Json::Null))
    }

    pub fn string(&self, name: &str, max: usize) -> Result<Option<String>, Bad> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        let Json::String(text) = value else {
            return Err(Bad::Arguments(format!("{name} must be a string.")));
        };
        if wordperch_core::utf16::utf16_len(text) > max {
            return Err(Bad::Arguments(format!("{name} is longer than {max} characters.")));
        }
        Ok(Some(text.clone()))
    }

    pub fn required(&self, name: &str, max: usize) -> Result<String, Bad> {
        self.string(name, max)?
            .filter(|t| !wordperch_core::utf16::is_blank(t))
            .ok_or_else(|| Bad::Arguments(format!("{name} is required.")))
    }

    pub fn int(&self, name: &str, min: i32, max: i32) -> Result<Option<i32>, Bad> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        let whole = || Bad::Arguments(format!("{name} must be a whole number."));
        let number = match value {
            Json::Literal(raw) => wordperch_core::json::int_or_null(raw).ok_or_else(whole)?,
            Json::Null | Json::String(_) | Json::Array(_) | Json::Object(_) => return Err(whole()),
        };
        if !(min..=max).contains(&number) {
            return Err(Bad::Arguments(format!("{name} must be from {min} to {max}.")));
        }
        Ok(Some(number))
    }

    pub fn flag(&self, name: &str) -> Result<Option<bool>, Bad> {
        match self.get(name) {
            None => Ok(None),
            Some(Json::Literal(raw)) => wordperch_core::json::boolean_or_null(raw)
                .map(Some)
                .ok_or_else(|| Bad::Arguments(format!("{name} must be true or false."))),
            Some(_) => Err(Bad::Arguments(format!("{name} must be true or false."))),
        }
    }

    pub fn raw(&self, name: &str) -> Option<&'a Json> {
        self.values.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}

pub trait Rpc<D: Db> {
    fn same_site(origin: &str, host: Option<&str>) -> bool;
    fn answered(call: &Call, result: &str) -> Reply;
    fn result(structured: &str) -> String;
    fn tool_error(text: &str, reason: Option<&str>) -> String;
    fn refused(reason: &str) -> String;
    fn library_unavailable() -> String;
    fn handle(version: Option<&str>, too_large: bool, body: &Parsed, caller: Caller<'_>) -> Outcome;
}
