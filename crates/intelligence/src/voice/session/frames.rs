use serde_json::{Value, json};
use wordperch_intelligence_api::voice::Place;
use wordperch_intelligence_api::voice::acts::Answer;
use wordperch_store::Error;

use crate::voice::commands::Unclear;
use crate::voice::places::Edge;

const ASKING: &str =
    "WordPerch is asking the reader first. Nothing has happened yet, so never say it has. Wait for their answer.";
const SENT: &str = "The reader's app hasn't confirmed this yet. Never say it is done.";

const FAILURES: [&str; 15] = [
    "book_private",
    "sign_in_required",
    "permission_denied",
    "invalid_note",
    "invalid_bookmark",
    "voice_moved_device",
    "voice_book_changed",
    "voice_nowhere_to_return",
    "voice_nothing_to_undo",
    "voice_action_not_found",
    "voice_action_changed",
    "voice_action_expired",
    "voice_question_open",
    "voice_reader_did_not",
    FAILED,
];

pub(super) const FAILED: &str = "voice_action_failed";

pub(super) const fn edge(edge: Edge) -> &'static str {
    match edge {
        Edge::First => "first",
        Edge::Last => "last",
    }
}

const fn reason(unclear: Unclear) -> &'static str {
    match unclear {
        Unclear::Action => "action",
        Unclear::Back => "back",
        Unclear::Chapter => "chapter",
        Unclear::OnlyNamed => "only_named",
        Unclear::Passage => "passage",
        Unclear::Words => "words",
    }
}

pub(super) const fn doubt(unclear: Unclear) -> &'static str {
    match unclear {
        Unclear::Action => "voice_unclear_action",
        Unclear::Back => "voice_unclear_back",
        Unclear::Chapter => "voice_unclear_chapter",
        Unclear::OnlyNamed => "voice_chapters_only_named",
        Unclear::Passage => "voice_unclear_passage",
        Unclear::Words => "voice_unclear_words",
    }
}

pub(super) fn place(place: &Place) -> Value {
    json!({"href": place.href, "offset": place.offset})
}

pub(super) fn with(mut frame: Value, field: &str, value: impl Into<Value>) -> Value {
    if let Some(fields) = frame.as_object_mut() {
        fields.insert(field.to_owned(), value.into());
    }
    frame
}

pub(super) fn unclear(why: Unclear) -> Value {
    json!({"type": "unclear", "reason": reason(why)})
}

pub(super) fn outcome(id: &str, action: &str, state: &str, more: Value) -> Value {
    let mut frame = json!({"type": "outcome", "id": id, "action": action, "state": state});
    if let (Some(frame), Value::Object(more)) = (frame.as_object_mut(), more) {
        frame.extend(more.into_iter().filter(|(_, value)| !value.is_null()));
    }
    frame
}

pub(super) fn failed(id: &str, action: &str, why: &str) -> Value {
    outcome(id, action, "failed", json!({"reason": why}))
}

pub(super) const fn code(error: &Error) -> &'static str {
    match error {
        Error::Failure(code) => code,
        Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => FAILED,
    }
}

pub(super) fn text<'a>(frame: &'a Value, field: &str) -> &'a str {
    frame.get(field).and_then(Value::as_str).unwrap_or_default()
}

pub(super) fn sent(action: &str) -> Value {
    json!({"action": action, "state": "sent", "note": SENT})
}

pub(super) fn answer(frame: &Value) -> Option<Answer> {
    let action = text(frame, "action");
    match text(frame, "type") {
        "action" => None,
        "question" => Some(Ok(json!({"action": action, "state": "asking", "note": ASKING}))),
        "unclear" => {
            let all = [
                Unclear::Back,
                Unclear::Chapter,
                Unclear::OnlyNamed,
                Unclear::Passage,
                Unclear::Words,
                Unclear::Action,
            ];
            let why = all.into_iter().find(|why| reason(*why) == text(frame, "reason"));
            Some(Err(doubt(why.unwrap_or(Unclear::Action))))
        }
        _ if text(frame, "state") == "failed" => {
            let code = FAILURES.into_iter().find(|code| *code == text(frame, "reason"));
            Some(Err(code.unwrap_or(FAILED)))
        }
        _ => {
            let mut told = json!({"action": action, "state": text(frame, "state")});
            for (field, named) in [("reason", "edge"), ("playing", "readingAloud"), ("undo", "canBeUndone")] {
                if let Some(value) = frame.get(field) {
                    told = with(told, named, value.clone());
                }
            }
            Some(Ok(told))
        }
    }
}
