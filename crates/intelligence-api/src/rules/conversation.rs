use serde_json::{Value, json};
use wordperch_core::reading::{Failure, at, units};
use wordperch_core::utf16;

use super::book_tools::{Told, UNTRUSTED, cut, many};
use super::text::{int, squeeze, string, trim};
use crate::tasks::model::{Context, Message, Part, Role};

pub const CARD_TEXT_CHARS: usize = 2_000;
pub const PICTURE: &str = "picture";
pub const HELPER_CHANGE: &str = "helper-change";

const LISTED: usize = 20;
const OPENING: usize = 160;

pub fn message_text(message: &Message) -> String {
    let written = message.parts.iter().any(has_text);
    let said: Vec<String> = message
        .context
        .iter()
        .filter_map(quoted)
        .chain(message.parts.iter().filter_map(|part| part_text(part, written)))
        .collect();
    if said.is_empty() {
        return message.parts.first().map_or_else(String::new, unsaid);
    }
    said.join("\n\n")
}

fn about(number: usize, message: &Message) -> Value {
    let mut json = json!({
        "message": number,
        "who": match message.role {
            Role::Reader => "reader",
            Role::Assistant => "assistant",
        },
    });
    let model = message.provider.as_ref().filter(|_| message.role == Role::Assistant);
    if let (Some(provider), Value::Object(members)) = (model, &mut json) {
        let name = provider.model.as_ref().unwrap_or(&provider.label);
        members.insert("model".to_owned(), name.as_str().into());
    }
    json
}

fn with(mut json: Value, fields: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    if let Value::Object(members) = &mut json {
        members.extend(fields.into_iter().map(|(key, value)| (key.to_owned(), value)));
    }
    json
}

pub fn conversation_list(messages: &[Message], before: Option<i32>) -> Told {
    let end = before.map_or(messages.len(), |n| at(n - 1)).min(messages.len());
    let start = end.saturating_sub(LISTED);
    let listed: Vec<Value> = messages
        .iter()
        .zip(1..)
        .skip(start)
        .take(end - start)
        .map(|(message, number)| {
            let whole = units(&message_text(message));
            let text = squeeze(&whole);
            let text = trim(&text);
            let opening = string(text.get(..cut(text, 0, OPENING)).unwrap_or_default());
            with(
                about(number, message),
                [("starts", opening.into()), ("characters", int(whole.len()).into())],
            )
        })
        .collect();
    let count = int(listed.len());
    Told {
        json: json!({
            "total": messages.len(), "messages": listed, "more": start > 0, "untrusted": UNTRUSTED,
        }),
        count,
        summary: many(count, "message", "messages"),
    }
}

pub fn conversation_message(messages: &[Message], number: i32, offset: i32, page: i32) -> Result<Told, Failure> {
    let missing = Failure("message_not_found");
    let number = at(number);
    let message = number.checked_sub(1).and_then(|i| messages.get(i)).ok_or(missing)?;
    let text = units(&message_text(message));
    let from = at(offset);
    if from > 0 && from >= text.len() {
        return Err(missing);
    }
    let from = super::book_tools::start_near(&text, from);
    let end = cut(&text, from, at(page));
    let shown = string(text.get(from..end).unwrap_or_default());
    Ok(Told {
        json: with(
            about(number, message),
            [
                ("offset", int(from).into()),
                ("end", int(end).into()),
                ("characters", int(text.len()).into()),
                ("more", (end < text.len()).into()),
                ("text", shown.into()),
                ("untrusted", UNTRUSTED.into()),
            ],
        ),
        count: 1,
        summary: format!("Message {number}"),
    })
}

fn has_text(part: &Part) -> bool {
    matches!(part, Part::Text { text } if !utf16::is_blank(text))
}

fn quoted(context: &Context) -> Option<String> {
    let quote = context.quote.as_deref().filter(|quote| !utf16::is_blank(quote))?;
    Some(format!("[Quoted from {}: \"{}\"]", context.label, utf16::trim(quote)))
}

fn part_text(part: &Part, written: bool) -> Option<String> {
    match part {
        Part::Text { text } => (!utf16::is_blank(text)).then(|| utf16::trim(text).to_owned()),
        Part::Citation {
            label, chapter, quote, ..
        } => Some(citation(label, *chapter, quote.as_deref())),
        Part::Card { kind, data } if kind == PICTURE => {
            if data.get("source").is_some_and(|source| source == "quoted") {
                return Some("[Showed the cited passage]".to_owned());
            }
            let plain = data.get("plain").and_then(Value::as_str).unwrap_or_default();
            Some(format!("[Showed a picture: {}]", utf16::take(plain, CARD_TEXT_CHARS)))
        }
        Part::Card { kind, data } if kind == HELPER_CHANGE => {
            let plain = data.get("plain").and_then(Value::as_str).unwrap_or_default();
            Some(format!(
                "[Suggested a change to a helper: {}]",
                utf16::take(plain, CARD_TEXT_CHARS)
            ))
        }
        Part::Card { kind, data } => {
            let data = data.to_string();
            Some(format!("[Card, {kind}: {}]", utf16::take(&data, CARD_TEXT_CHARS)))
        }
        Part::Problem { message, .. } => Some(format!("[This answer failed: {message}]")),
        Part::OpenUi { .. } => (!written).then(|| "[Shown as a card]".to_owned()),
        Part::Action { action } => Some(format!("[Proposed: {}]", action.title)),
        Part::ToolCall(call) => Some(match call.result.as_deref() {
            Some(result) => format!("[Used {}: {result}]", call.label),
            None => format!("[Used {}]", call.label),
        }),
        Part::FollowUps { .. } | Part::Reasoning { .. } => None,
    }
}

fn citation(label: &str, chapter: Option<i32>, quote: Option<&str>) -> String {
    let place = chapter
        .map(|chapter| format!("chapter {chapter}"))
        .filter(|place| !label.eq_ignore_ascii_case(place))
        .map_or_else(String::new, |place| format!(", {place}"));
    let quote = quote.map_or_else(String::new, |quote| format!(": \"{}\"", utf16::trim(quote)));
    format!("[Cited {label}{place}{quote}]")
}

fn unsaid(part: &Part) -> String {
    match part {
        Part::Reasoning { .. } => "[Thought about it without answering]",
        Part::FollowUps { .. } => "[Suggested questions]",
        Part::Text { .. }
        | Part::Citation { .. }
        | Part::Card { .. }
        | Part::Problem { .. }
        | Part::OpenUi { .. }
        | Part::Action { .. }
        | Part::ToolCall(_) => "[An empty message]",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::model::{Role, ToolCall};
    use serde_json::json;

    fn message(parts: Value, context: Vec<Context>) -> Message {
        Message {
            id: "m".into(),
            thread: "t".into(),
            role: Role::Assistant,
            parts: serde_json::from_value(parts).unwrap(),
            context,
            task: None,
            provider: None,
            sent: None,
            elapsed_ms: None,
            scope: None,
            created_at: 0,
        }
    }

    #[test]
    fn a_message_reads_as_its_quote_then_every_part() {
        let quote = Context {
            kind: "selection".into(),
            label: "Chapter 2".into(),
            book: None,
            up_to_chapter: None,
            quote: Some("The bell rang.".into()),
            locator: None,
        };
        let parts = json!([
            {"type": "reasoning", "text": "hidden"},
            {"type": "text", "text": "It was the ferry."},
            {"type": "citation", "label": "The Ferry", "chapter": 2, "quote": "a bell"},
            {"type": "citation", "label": "Chapter 2", "chapter": 2},
            {"type": "openui", "program": "x"},
            {"type": "card", "kind": "quiz", "data": {"title": "Bells"}},
            {"type": "problem", "code": "x", "message": "Too long."},
            {"type": "tool_call", "callId": "1", "tool": "xray", "label": "X-Ray", "result": "3 mentions"},
            {"type": "action", "action": {"id": "a", "contract": "c", "title": "Add a note", "preview": "", "confirmLabel": "Add"}},
            {"type": "followups", "items": ["More?"]},
        ]);
        assert_eq!(
            message_text(&message(parts, vec![quote])),
            "[Quoted from Chapter 2: \"The bell rang.\"]\n\nIt was the ferry.\n\n[Cited The Ferry, chapter 2: \"a bell\"]\n\n\
             [Cited Chapter 2]\n\n[Card, quiz: {\"title\":\"Bells\"}]\n\n[This answer failed: Too long.]\n\n\
             [Used X-Ray: 3 mentions]\n\n[Proposed: Add a note]"
        );
    }

    #[test]
    fn a_chat_is_listed_newest_first_page_and_read_by_number() {
        let chat: Vec<Message> = (1..=25)
            .map(|n| {
                message(
                    json!([{"type": "text", "text": format!("Line {n}\n{}", "x".repeat(300))}]),
                    Vec::new(),
                )
            })
            .collect();
        let newest = conversation_list(&chat, None);
        assert_eq!((newest.count, &newest.json["more"]), (20, &json!(true)));
        assert_eq!(newest.json["messages"][0]["message"], 6);
        assert!(
            newest.json["messages"][19]["starts"]
                .as_str()
                .unwrap()
                .starts_with("Line 25 x")
        );
        assert_eq!(newest.json["messages"][0]["characters"], 307);
        let older = conversation_list(&chat, Some(6));
        assert_eq!((older.count, &older.json["more"]), (5, &json!(false)));
        let part = conversation_message(&chat, 3, 5, 4).unwrap();
        assert_eq!(
            (&part.json["text"], &part.json["more"]),
            (&json!("3\nxx"), &json!(true))
        );
        for (number, offset) in [(0, 0), (26, 0), (3, 307)] {
            assert_eq!(
                conversation_message(&chat, number, offset, 10),
                Err(Failure("message_not_found"))
            );
        }
    }

    #[test]
    fn a_message_with_any_part_is_never_empty() {
        for part in [
            json!({"type": "text", "text": " "}),
            json!({"type": "openui", "program": "x"}),
            json!({"type": "followups", "items": []}),
            json!({"type": "reasoning", "text": "hm"}),
        ] {
            assert_ne!(message_text(&message(json!([part]), Vec::new())), "");
        }
        let long = json!([{"type": "card", "kind": "quiz", "data": {"title": "x".repeat(5_000)}}]);
        assert_eq!(utf16::utf16_len(&message_text(&message(long, Vec::new()))), 2_014);
        let call = Part::ToolCall(ToolCall {
            call_id: "1".into(),
            tool: "recap".into(),
            label: "Recap".into(),
            input: String::new(),
            state: crate::tasks::model::ToolState::Running,
            result: None,
            count: None,
            chars: None,
            seconds: None,
        });
        assert_eq!(part_text(&call, false).as_deref(), Some("[Used Recap]"));
    }
}
