use wordperch_core::utf16;
use wordperch_mcp_api::tools::{PASSAGE_TOOL, Tools as _};
use wordperch_mcp_api::turn::{ToolEvent, TurnProject};

use super::{READS, given};
use crate::Services;

const LONGEST_WORDS: usize = 60;

fn short(event: &ToolEvent, name: &str) -> Option<String> {
    let text = given(event, name)?;
    let text = utf16::trim(&text);
    if utf16::utf16_len(text) <= LONGEST_WORDS {
        return Some(text.to_owned());
    }
    Some(format!("{}…", utf16::take(text, LONGEST_WORDS - 1)))
}

fn number(event: &ToolEvent, name: &str) -> Option<String> {
    let above = |number: &String| number.parse::<i64>().is_ok_and(|number| number > 0);
    given(event, name).filter(|number| event.numbered && above(number))
}

fn chapters(event: &ToolEvent) -> String {
    match (number(event, "from"), number(event, "to")) {
        (Some(from), Some(to)) if from == to => format!("chapter {from}"),
        (Some(from), Some(to)) => format!("chapters {from} to {to}"),
        (Some(from), None) => format!("the book from chapter {from}"),
        (None, Some(to)) => format!("the book up to chapter {to}"),
        (None, None) => "the book so far".to_owned(),
    }
}

fn title(event: &ToolEvent, project: Option<&TurnProject>) -> Option<String> {
    let asked = given(event, "book_id")?;
    let book = project?.books.iter().find(|book| book.id == asked)?;
    let title = utf16::trim(&book.title);
    let short = if utf16::utf16_len(title) <= LONGEST_WORDS {
        title.to_owned()
    } else {
        format!("{}…", utf16::take(title, LONGEST_WORDS - 1))
    };
    Some(format!("“{short}”"))
}

pub(super) fn label<S: Services>(event: &ToolEvent, project: Option<&TurnProject>) -> String {
    let label = plain_label::<S>(event);
    let Some(title) = title(event, project) else {
        return label;
    };
    if label.contains("the book") {
        label.replacen("the book", &title, 1)
    } else {
        format!("{label} in {title}")
    }
}

fn plain_label<S: Services>(event: &ToolEvent) -> String {
    let over = event.state == "done";
    let either = |doing: &str, done: &str| if over { done } else { doing }.to_owned();
    let about = |doing: &str, done: &str, what: &str| format!("{} {what}", either(doing, done));
    match event.tool.as_str() {
        "list_chapters" => either("Looking at the chapters", "Looked at the chapters"),
        READS => {
            let chapter = number(event, "chapter").map_or_else(|| "a chapter".to_owned(), |n| format!("chapter {n}"));
            about("Reading", "Read", &chapter)
        }
        "search_book" => {
            let searched = either("Searching the book", "Searched the book");
            short(event, "query").map_or(searched.clone(), |words| format!("{searched} for “{words}”"))
        }
        "xray" => about(
            "Looking up",
            "Looked up",
            &short(event, "name").unwrap_or_else(|| "a name".to_owned()),
        ),
        "recap" => about("Going over", "Went over", &chapters(event)),
        "search_library" => about("Looking through", "Looked through", "your library"),
        "list_notes" => about("Reading", "Read", "your notes"),
        "read_conversation" => either("Reading back over this chat", "Read back over this chat"),
        "list_chats" | "search_chats" | "read_chat" => about("Looking through", "Looked through", "your other chats"),
        "remember" => either("Keeping something for next time", "Kept something for next time"),
        "forget" => either("Forgetting what you asked", "Forgot what you asked"),
        "list_pages" => about("Looking through", "Looked through", "your notebook"),
        "read_page" => about("Reading", "Read", "a page of your notebook"),
        "write_page" => about(
            "Writing",
            "Wrote",
            &short(event, "title").map_or_else(|| "a new page".to_owned(), |title| format!("“{title}”")),
        ),
        "change_page" => about("Writing on", "Wrote on", "your page"),
        "link_pages" => about("Linking", "Linked", "two pages"),
        "show" => either("Drawing a picture", "Drew a picture"),
        "change" => either("Changing the picture", "Changed the picture"),
        "point" => either("Pointing at something", "Pointed at something"),
        "ask" => either("Asking you something", "Asked you something"),
        "go_on_reading" => either("Going on with the book", "Went on with the book"),
        "end_conversation" => either("Ending the conversation", "Ended the conversation"),
        "go_back" => either("Going back", "Went back"),
        "go_forward" => either("Going forward", "Went forward"),
        "go_to_chapter" => either("Going to a chapter", "Went to a chapter"),
        "return_to_place" => either("Going back to your place", "Went back to your place"),
        "pause_reading" => either("Pausing the reading", "Paused the reading"),
        "continue_reading" => either("Starting to read aloud", "Started reading aloud"),
        "bookmark_passage" => either("Bookmarking the passage", "Bookmarked the passage"),
        "write_note" => either("Writing a note", "Wrote a note"),
        "undo_page_change" | "undo_last" => either("Undoing the last change", "Undid the last change"),
        "read_note_rules" => about("Looking at", "Looked at", "how your notes are kept"),
        "change_note_rules" => about("Changing", "Changed", "how your notes are kept"),
        "try_note_rules" => about("Trying it", "Tried it", "on one of your pages"),
        "keep_note_trial" => either("Doing what you answered", "Did what you answered"),
        "list_helpers" => about("Looking at", "Looked at", "your helpers"),
        "describe_helper" => about("Looking at", "Looked at", "one of your helpers"),
        "change_helper" => about("Working out", "Worked out", "a change to your helper"),
        PASSAGE_TOOL => about("Reading", "Read", "the passage"),
        other => S::McpTools::turn_title(other).to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use wordperch_mcp_api::json::Json;

    use super::*;
    use crate::Tested;

    fn said(tool: &str, args: &[(&str, &str)], state: &'static str) -> String {
        let args = args
            .iter()
            .map(|(name, value)| ((*name).to_owned(), Json::String((*value).to_owned())));
        plain_label::<Tested>(&ToolEvent {
            call_id: "call-1".into(),
            tool: tool.into(),
            args: args.collect(),
            numbered: true,
            state,
            summary: None,
            count: None,
            chars: 0,
            spent: None,
            card: None,
        })
    }

    #[test]
    fn a_step_says_what_is_happening_and_then_what_happened() {
        for (tool, args, doing, done) in [
            (
                "get_chapter",
                &[("chapter", "15")][..],
                "Reading chapter 15",
                "Read chapter 15",
            ),
            (
                "search_book",
                &[("query", "iron key")],
                "Searching the book for “iron key”",
                "Searched the book for “iron key”",
            ),
            (
                "search_book",
                &[("query", " ")],
                "Searching the book",
                "Searched the book",
            ),
            ("xray", &[("name", "Jory")], "Looking up Jory", "Looked up Jory"),
            ("recap", &[], "Going over the book so far", "Went over the book so far"),
            (
                "recap",
                &[("from", "2"), ("to", "4")],
                "Going over chapters 2 to 4",
                "Went over chapters 2 to 4",
            ),
            (
                "recap",
                &[("from", "3"), ("to", "3")],
                "Going over chapter 3",
                "Went over chapter 3",
            ),
            ("list_notes", &[], "Reading your notes", "Read your notes"),
            ("show", &[], "Drawing a picture", "Drew a picture"),
            (
                "go_to_chapter",
                &[("chapter", "4")],
                "Going to a chapter",
                "Went to a chapter",
            ),
        ] {
            assert_eq!(said(tool, args, "running"), doing);
            assert_eq!(
                said(tool, args, "refused"),
                doing,
                "a refused step never says it was done"
            );
            assert_eq!(said(tool, args, "done"), done);
        }
        assert_eq!(said("elsewhere", &[], "running"), "Looked it up");
    }

    #[test]
    fn a_step_of_another_chat_never_names_its_key() {
        assert_eq!(
            said("read_chat", &[("chat", "c2")], "done"),
            "Looked through your other chats"
        );
        assert_eq!(said("forget", &[("item", "k1")], "done"), "Forgot what you asked");
    }

    #[test]
    fn a_long_search_is_cut_short() {
        let label = said("search_book", &[("query", &"key ".repeat(40))], "running");
        assert!(label.ends_with("…”") && utf16::utf16_len(&label) < 90, "{label}");
    }
}
