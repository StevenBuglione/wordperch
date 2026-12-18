//! The assistant's rule-based turns (Kotlin `assistant/AssistantTurns.kt`'s `executeAssistantTurn`): a choice between
//! editions and its answer, a reading pace, and a lookup in what the reader may read. No model is asked. Each turn is
//! kept in `assistant_turn`, its reply as kotlinx's default `Json` writes it (no defaults), and an operation sent again
//! answers the kept reply.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wordperch_accounts::{Error, Result};
use wordperch_content::java::chars::compare_to_ignore_case;
use wordperch_domain::intelligence::turns;
use wordperch_domain::kotlin;
use wordperch_domain::reading::anchor::valid_offsets;
use wordperch_domain::reading::units;
use wordperch_domain::thrown::{self, Start};
use wordperch_reading::evidence;

use super::decode;

/// `AssistantCandidateOption`: as a request names it, as a reply writes it, and as a pending choice keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CandidateOption {
    pub option_id: String,
    pub ordinal: i32,
    pub label: String,
    #[serde(default)]
    pub series_id: Option<String>,
    #[serde(default)]
    pub edition_id: Option<String>,
    #[serde(default)]
    pub href: Option<String>,
    #[serde(default)]
    pub requested_wpm: Option<i32>,
}

fn jeff() -> String {
    "Jeff".to_owned()
}

/// `AssistantTurnRequest`, read as strictly as Kotlin's `Json` reads it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TurnRequest {
    pub query: String,
    #[serde(default)]
    pub edition_id: Option<String>,
    #[serde(default)]
    pub href: String,
    #[serde(default)]
    pub offset: i32,
    #[serde(default)]
    pub screen_revision: i32,
    #[serde(default)]
    pub target_display_id: Option<String>,
    #[serde(default)]
    pub pending_turn_id: Option<String>,
    #[serde(default)]
    pub temporary_chapter_href: Option<String>,
    #[serde(default = "jeff")]
    pub assistant_name: String,
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub available_candidates: Vec<CandidateOption>,
}

/// `AssistantActionReceipt`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Receipt {
    pub action: String,
    #[serde(default)]
    pub applied_wpm: Option<i32>,
    #[serde(default)]
    pub chosen_series_id: Option<String>,
    #[serde(default)]
    pub chosen_edition_id: Option<String>,
    #[serde(default)]
    pub chosen_href: Option<String>,
    #[serde(default)]
    pub presentation_revision: Option<i32>,
    #[serde(default)]
    pub cancelled: bool,
}

/// `AssistantCitation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Citation {
    pub edition_id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
}

/// `AssistantTurnResponse`, as Ktor writes it (every field), and read back from what a turn kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TurnResponse {
    pub turn_id: String,
    pub assistant_name: String,
    pub intent: String,
    pub reply: String,
    #[serde(default)]
    pub citations: Vec<Citation>,
    #[serde(default)]
    pub receipt: Option<Receipt>,
    #[serde(default)]
    pub pending_options: Vec<CandidateOption>,
    #[serde(default)]
    pub pending_expires_at: Option<i64>,
    #[serde(default)]
    pub used_temporary_chapter: Option<String>,
}

impl TurnResponse {
    fn new(turn_id: &str, assistant_name: &str, intent: &str, reply: &str) -> Self {
        TurnResponse {
            turn_id: turn_id.to_owned(),
            assistant_name: assistant_name.to_owned(),
            intent: intent.to_owned(),
            reply: reply.to_owned(),
            citations: Vec::new(),
            receipt: None,
            pending_options: Vec::new(),
            pending_expires_at: None,
            used_temporary_chapter: None,
        }
    }
}

/// `value` as kotlinx's default `Json` writes it: an object without its `null`s, `false`s and empty lists, which are
/// all the defaults these classes have.
fn without_defaults<T: Serialize>(value: &T) -> Value {
    match serde_json::to_value(value).unwrap_or(Value::Null) {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .filter(|(_, v)| {
                    !matches!(v, Value::Null | Value::Bool(false)) && v.as_array().is_none_or(|a| !a.is_empty())
                })
                .map(|(k, v)| match v {
                    Value::Array(items) => (k, Value::Array(items.iter().map(without_defaults).collect())),
                    Value::Object(_) => (k, without_defaults(&v)),
                    v => (k, v),
                })
                .collect::<Map<String, Value>>(),
        ),
        other => other,
    }
}

/// One turn, read and kept for `principal` at `now`.
struct Turn<'a> {
    db: &'a Connection,
    principal: &'a str,
    request: &'a TurnRequest,
    query: &'a str,
    name: &'a str,
    id: String,
    now: i64,
}

/// `executeAssistantTurn`.
pub fn run_turn(db: &Connection, principal: &str, request: &TurnRequest, now: i64) -> Result<TurnResponse> {
    let query = kotlin::trim(&request.query);
    if query.is_empty() || kotlin::utf16_len(query) > 1000 || query.chars().any(kotlin::is_iso_control) {
        return Err(Error::Failure("invalid_assistant_turn"));
    }
    let name = kotlin::trim(&request.assistant_name);
    let name = if (1..=40).contains(&kotlin::utf16_len(name)) && !name.chars().any(kotlin::is_iso_control) {
        name
    } else {
        "Jeff"
    };
    if let Some(operation) = &request.operation_id {
        let kept: Option<String> = db
            .query_row(
                "SELECT response_json FROM assistant_turn WHERE principal_id=? AND operation_id=?",
                [principal, operation.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(kept) = kept {
            return decode(&kept, Start::Object);
        }
    }
    if let Some(display) = &request.target_display_id {
        owned_display(db, principal, display)?;
    }
    let turn = Turn {
        db,
        principal,
        request,
        query,
        name,
        id: wordperch_accounts::uuid()?,
        now,
    };
    if let Some(pending) = &request.pending_turn_id {
        return turn.resolve(pending);
    }
    turn.decide()
}

fn owned_display(db: &Connection, principal: &str, display: &str) -> Result<()> {
    db.query_row(
        "SELECT 1 FROM display_device WHERE id=? AND principal_id=?",
        [display, principal],
        |_| Ok(()),
    )
    .optional()?
    .ok_or(Error::Failure("display_not_found"))
}

impl Turn<'_> {
    /// A turn with no pending choice: several editions to choose from, a pace, a lookup, or nothing to do.
    fn decide(&self) -> Result<TurnResponse> {
        let query = units(self.query);
        let wpm = turns::pace(&query);
        let chapter = turns::chapter(&query);
        let candidates = &self.request.available_candidates;
        if candidates.len() > 1 && turns::contains_ignoring_case(&query, "open") {
            let options: Vec<CandidateOption> = candidates
                .iter()
                .enumerate()
                .map(|(i, option)| CandidateOption {
                    ordinal: i32::try_from(i + 1).unwrap_or(i32::MAX),
                    href: option
                        .href
                        .clone()
                        .or_else(|| chapter.map(|c| format!("chapter-{c}.xhtml"))),
                    requested_wpm: option.requested_wpm.or(wpm),
                    ..option.clone()
                })
                .collect();
            let expires = self.now + 120;
            let reply = "Multiple matching editions were found. Choose one by number on this screen.";
            let mut response = TurnResponse::new(&self.id, self.name, "clarify_selection", reply);
            response.pending_options.clone_from(&options);
            response.pending_expires_at = Some(expires);
            let kept = Value::Array(options.iter().map(without_defaults).collect()).to_string();
            return self.keep(response, Some(&kept), Some(expires));
        }
        if let Some(wpm) = wpm
            && !self.query.contains('?')
            && candidates.is_empty()
        {
            let mut response = TurnResponse::new(
                &self.id,
                self.name,
                "set_pace",
                &format!("Set reading pace to {wpm} WPM."),
            );
            response.receipt = Some(Receipt {
                action: "set_pace".into(),
                applied_wpm: Some(wpm),
                ..Receipt::default()
            });
            return self.keep(response, None, None);
        }
        if let Some(edition) = &self.request.edition_id {
            let temporary = self.request.temporary_chapter_href.as_deref();
            let citations = citations(self.db, self.principal, edition, self.query, temporary)?;
            let reply = match citations.len() {
                0 => "No grounded match was found within your confirmed reading scope. Your bookmark was not changed."
                    .to_owned(),
                1 => "Found 1 verified passage match within your permitted reading scope.".to_owned(),
                n => format!("Found {n} verified passage matches within your permitted reading scope."),
            };
            let mut response = TurnResponse::new(&self.id, self.name, "grounded_lookup", &reply);
            response.used_temporary_chapter = temporary
                .filter(|t| citations.iter().any(|c| c.href == *t))
                .map(str::to_owned);
            response.citations = citations;
            return self.keep(response, None, None);
        }
        self.keep(
            TurnResponse::new(&self.id, self.name, "noop", "Select a book or command to continue."),
            None,
            None,
        )
    }

    /// The answer to a pending choice: cancelled, or one of its options by number, ID or label.
    fn resolve(&self, pending: &str) -> Result<TurnResponse> {
        let (screen, kept, expires): (i32, Option<String>, Option<i64>) = self
            .db
            .query_row(
                "SELECT screen_revision, pending_options_json, pending_expires_at
            FROM assistant_turn WHERE id=? AND principal_id=?",
                [pending, self.principal],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or(Error::Failure("assistant_turn_not_found"))?;
        let (Some(kept), Some(_)) = (kept, expires.filter(|&e| e > self.now)) else {
            return Err(Error::Failure("clarification_expired"));
        };
        let query = units(self.query);
        if turns::cancels(&query) {
            self.settle(pending)?;
            let reply = "Cancelled pending selection. Your current reading position was not changed.";
            let mut response = TurnResponse::new(&self.id, self.name, "cancel_clarification", reply);
            response.receipt = Some(Receipt {
                action: "cancel".into(),
                cancelled: true,
                ..Receipt::default()
            });
            return self.keep(response, None, None);
        }
        if self.request.screen_revision != screen {
            return Err(Error::Failure("screen_revision_changed"));
        }
        let options: Vec<CandidateOption> = decode(&kept, Start::Array)?;
        let picked = turns::ordinal(&query);
        let chosen = options
            .iter()
            .find(|o| Some(o.ordinal) == picked)
            .or_else(|| {
                options
                    .iter()
                    .find(|o| o.option_id == self.query || compare_to_ignore_case(&units(&o.label), &query) == 0)
            })
            .ok_or(Error::Failure("invalid_clarification_choice"))?;
        self.settle(pending)?;
        let at = chosen
            .requested_wpm
            .map_or_else(String::new, |w| format!(" at {w} WPM"));
        let reply = format!("Selected {}{at}.", chosen.label);
        let mut response = TurnResponse::new(&self.id, self.name, "clarification_resolved", &reply);
        response.receipt = Some(Receipt {
            action: "open_selection".into(),
            applied_wpm: chosen.requested_wpm,
            chosen_series_id: chosen.series_id.clone(),
            chosen_edition_id: chosen.edition_id.clone(),
            chosen_href: chosen.href.clone(),
            ..Receipt::default()
        });
        self.keep(response, None, None)
    }

    /// The pending choice is answered: it can't be answered again.
    fn settle(&self, pending: &str) -> Result<()> {
        self.db.execute(
            "UPDATE assistant_turn SET pending_options_json=NULL, pending_expires_at=NULL WHERE id=?",
            [pending],
        )?;
        Ok(())
    }

    /// `persistTurn`, then the reply.
    fn keep(&self, response: TurnResponse, options: Option<&str>, expires: Option<i64>) -> Result<TurnResponse> {
        let r = self.request;
        self.db.execute(
            "INSERT INTO assistant_turn(
            id, principal_id, edition_id, href, utf16_offset, screen_revision, target_display_id,
            assistant_name, query_text, intent, pending_options_json, pending_expires_at,
            temporary_chapter_href, response_json, operation_id, created_at
        ) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                self.id,
                self.principal,
                r.edition_id,
                r.href,
                r.offset,
                r.screen_revision,
                r.target_display_id,
                self.name,
                r.query,
                response.intent,
                options,
                expires,
                r.temporary_chapter_href,
                without_defaults(&response).to_string(),
                r.operation_id,
                self.now,
            ],
        )?;
        Ok(response)
    }
}

/// `findPermittedCitations`: for each section with blocks, in reading order, the sentence holding the first search
/// word found in what the reader has confirmed (or in all of `temporary`, for this turn only). At most five.
fn citations(
    db: &Connection,
    principal: &str,
    edition: &str,
    query: &str,
    temporary: Option<&str>,
) -> Result<Vec<Citation>> {
    let terms = turns::lookup_terms(query);
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let sections: Vec<(String, String)> = db
        .prepare(
            "SELECT b.href, r.text
        FROM reading_block b
        JOIN reading_resource r ON r.edition_id=b.edition_id AND r.href=b.href
        WHERE b.edition_id=?
        GROUP BY b.href
        ORDER BY min(b.spine_index)",
        )?
        .query_map([edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut reach = None;
    let mut found = Vec::new();
    for (href, full) in sections {
        let text = units(&full);
        let end = if temporary == Some(href.as_str()) {
            i32::try_from(text.len()).unwrap_or(i32::MAX)
        } else {
            if reach.is_none() {
                reach = Some(evidence::confirmed_reach(db, principal, edition)?);
            }
            reach.as_ref().map_or(0, |r| r.prefix(&href))
        };
        if end <= 0 {
            continue;
        }
        let end = if valid_offsets(&text, 0, end) { end } else { end - 1 };
        let permitted = text
            .get(..usize::try_from(end).unwrap_or(0))
            .ok_or_else(|| Error::Unhandled(thrown::substring(0, end.into(), text.len())))?;
        if let Some((start, stop)) = sentence(permitted, &terms)? {
            let (from, to) = (
                i32::try_from(start).unwrap_or(i32::MAX),
                i32::try_from(stop).unwrap_or(i32::MAX),
            );
            if stop > start && valid_offsets(&text, from, to) {
                let quote = kotlin::from_units(&text[start..stop]);
                found.push(Citation {
                    edition_id: edition.to_owned(),
                    href,
                    start: from,
                    end: to,
                    quote,
                });
            }
        }
    }
    found.truncate(5);
    Ok(found)
}

/// The sentence of `permitted` around the first of `terms` its lower case holds, as Kotlin finds it: the term's
/// place is in the lower-cased text, which `İ` makes longer.
fn sentence(permitted: &[u16], terms: &[String]) -> Result<Option<(usize, usize)>> {
    let lowered = String::from_utf16_lossy(permitted).to_lowercase();
    let Some(byte) = terms.iter().find_map(|t| lowered.find(t.as_str())) else {
        return Ok(None);
    };
    let at = kotlin::utf16_len(&lowered[..byte]);
    let dot = u16::from(b'.');
    let last = permitted.len().checked_sub(1);
    let start = last
        .and_then(|last| permitted[..=at.min(last)].iter().rposition(|&u| u == dot))
        .map_or(0, |i| i + 1);
    let mut from = start;
    while from < at {
        let unit = *permitted
            .get(from)
            .ok_or_else(|| Error::Unhandled(thrown::char_at(from, permitted)))?;
        if !char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace) {
            break;
        }
        from += 1;
    }
    let stop = permitted
        .get(at..)
        .and_then(|rest| rest.iter().position(|&u| u == dot))
        .map_or(permitted.len(), |i| at + i + 1);
    Ok(Some((from, stop)))
}
