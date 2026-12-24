use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wordperch_core::utf16;
use wordperch_mcp_api::rpc::{Arguments, Bad};
use wordperch_mcp_api::turn::TurnGrant;
use wordperch_notebook_api::{Beside, Line, LineKind, Tweak};

use super::super::super::{Fail, failure};
use super::{READ_FIRST, open_page};

pub(super) fn wrong(text: impl Into<String>) -> Fail {
    Fail::Bad(Bad::Arguments(text.into()))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LineAsked {
    pub(super) text: String,
    pub(super) kind: Option<String>,
    #[serde(default)]
    pub(super) links: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChangeAsked {
    pub(super) r#do: String,
    pub(super) line: Option<String>,
    pub(super) text: Option<String>,
    pub(super) kind: Option<String>,
    pub(super) after: Option<String>,
    #[serde(default)]
    pub(super) links: Vec<String>,
}

pub(super) fn list<T: DeserializeOwned>(args: &Arguments<'_>, name: &str) -> Result<Vec<T>, Fail> {
    let given = args.get(name).ok_or_else(|| wrong(format!("{name} is required.")))?;
    let text = given.to_json().map_err(|_| wrong(format!("{name} can't be read.")))?;
    serde_json::from_str(&text).map_err(|error| wrong(format!("{name}: {error}")))
}

fn line_kind(name: &str) -> Result<LineKind, Fail> {
    Ok(match name {
        "text" => LineKind::Text,
        "heading" => LineKind::Heading,
        "list" => LineKind::List,
        "numbered" => LineKind::Numbered,
        "todo" => LineKind::Todo,
        "callout" => LineKind::Callout,
        "question" => LineKind::Question,
        "quote" => LineKind::Quote,
        "picture" => LineKind::Picture,
        _ => return Err(wrong("kind isn't one of the kinds a line can have.")),
    })
}

pub(super) fn asked_for(grant: &TurnGrant, args: &Arguments<'_>) -> Result<String, Fail> {
    match args.string("page", 12)?.filter(|key| !utf16::is_blank(key)) {
        Some(key) => page_of(grant, &key),
        None => open_page(grant)
            .map(|open| open.page)
            .ok_or_else(|| failure("notebook_which_page")),
    }
}

pub(super) fn page_of(grant: &TurnGrant, key: &str) -> Result<String, Fail> {
    let desk = grant.desk();
    let seen = desk.find(key).ok_or_else(|| failure(READ_FIRST))?;
    Ok(seen.id.clone())
}

pub(super) fn line_of(grant: &TurnGrant, page: &str, key: Option<&str>) -> Result<String, Fail> {
    let key = key.ok_or_else(|| wrong("line is required for that change."))?;
    let desk = grant.desk();
    let line = desk.known(page).and_then(|seen| seen.line(key));
    Ok(line.ok_or_else(|| failure(READ_FIRST))?.to_owned())
}

fn beside(grant: &TurnGrant, page: &str, after: Option<&str>) -> Result<Beside, Fail> {
    Ok(match after {
        None | Some("end" | "") => Beside::End,
        Some("start") => Beside::Start,
        Some(key) => Beside::After(line_of(grant, page, Some(key))?),
    })
}

pub(super) fn line(grant: &TurnGrant, text: String, kind: Option<&str>, links: &[String]) -> Result<Line, Fail> {
    let kind = kind.map_or(Ok(LineKind::Text), line_kind)?;
    let links = links.iter().map(|key| page_of(grant, key)).collect::<Result<_, _>>()?;
    let drawn = |name: &str| {
        let kept = grant.live.as_ref()?.pages.picture(name)?;
        serde_json::from_str(&kept).ok()
    };
    let picture: Option<Value> = (kind == LineKind::Picture).then(|| drawn(&text)).flatten();
    Ok(Line {
        kind,
        text: if kind == LineKind::Picture { String::new() } else { text },
        links,
        picture,
    })
}

pub(super) fn tweak(grant: &TurnGrant, page: &str, asked: ChangeAsked) -> Result<Tweak, Fail> {
    let text = |text: Option<String>| text.ok_or_else(|| wrong("text is required for that change."));
    Ok(match asked.r#do.as_str() {
        "add" => Tweak::Add {
            line: line(grant, text(asked.text)?, asked.kind.as_deref(), &asked.links)?,
            beside: beside(grant, page, asked.after.as_deref())?,
        },
        "reword" => Tweak::Reword {
            block: line_of(grant, page, asked.line.as_deref())?,
            text: text(asked.text)?,
            kind: asked.kind.as_deref().map(line_kind).transpose()?,
        },
        "move" => Tweak::Move {
            block: line_of(grant, page, asked.line.as_deref())?,
            beside: beside(grant, page, asked.after.as_deref())?,
        },
        "remove" => Tweak::Remove {
            block: line_of(grant, page, asked.line.as_deref())?,
        },
        "title" => Tweak::Title(text(asked.text)?),
        _ => return Err(wrong("do must be add, reword, move, remove or title.")),
    })
}
