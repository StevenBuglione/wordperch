use super::super::format::Unread;

#[derive(serde::Deserialize, serde::Serialize)]
struct MarkupReply {
    href: String,
    marks: Vec<MarkReply>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct MarkReply {
    start: i64,
    end: i64,
    kind: String,
    level: Option<i64>,
    note: Option<String>,
    image: Option<String>,
    alt: Option<String>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct LayoutReply<'a> {
    #[serde(borrow)]
    text: &'a serde_json::value::RawValue,
    #[serde(borrow)]
    widths: &'a serde_json::value::RawValue,
    #[serde(borrow)]
    pages: &'a serde_json::value::RawValue,
    #[serde(default)]
    comic: bool,
    direction: Option<String>,
    series: Option<String>,
    number: Option<String>,
}

pub(super) fn layout_reply(json: &str) -> Result<String, Unread> {
    let reply: LayoutReply<'_> = serde_json::from_str(json).map_err(|e| Unread::Internal(e.to_string()))?;
    serde_json::to_string(&reply).map_err(|e| Unread::Internal(e.to_string()))
}

pub(super) fn markup_reply(json: &str) -> Result<String, Unread> {
    let reply: MarkupReply = serde_json::from_str(json).map_err(|e| Unread::Internal(e.to_string()))?;
    serde_json::to_string(&reply).map_err(|e| Unread::Internal(e.to_string()))
}
