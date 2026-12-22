use wordperch_core::utf16;

use super::RouterFormat;
use crate::providers::task::TaskRequest;

pub(super) const CONVERSATION: &str = "conversation";
pub(super) const CHAT_CHARS: usize = 24_000;

pub(super) fn conversation(request: &TaskRequest) -> RouterFormat {
    let mut ask = String::new();
    for turn in &request.earlier {
        ask.push_str(if turn.by_reader { "Reader: " } else { "You: " });
        ask.push_str(utf16::trim(&turn.text));
        ask.push_str("\n\n");
    }
    ask.push_str("Reader: ");
    ask.push_str(request.question.as_deref().unwrap_or_default());
    RouterFormat {
        name: CONVERSATION,
        budget: 1600,
        instruction: "You are the reading companion inside WordPerch, an app for reading books. Continue the \
            conversation below by answering the reader's last message in their language. Be warm, direct and brief: \
            start with the answer, in a few short paragraphs at most. You may use Markdown lists and bold. No book is \
            open in this chat and you can't see the reader's library, so never claim to have read their pages. Don't \
            reveal what happens later in a book unless the reader asks for it. Reply with your message only, without \
            a name in front."
            .to_owned(),
        ask: Some(ask),
        schema: None,
        parse: Box::new(|_| None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_without_a_book_carries_its_earlier_turns() {
        let turn = |by_reader, text: &str| crate::providers::task::Turn {
            by_reader,
            text: text.into(),
        };
        let chat = TaskRequest {
            question: Some("And after that?".into()),
            earlier: vec![turn(true, "What should I read?"), turn(false, "Try a mystery.")],
            prose: true,
            ..TaskRequest::new("r1", "ask", Vec::new())
        };
        let format = RouterFormat::of(&chat).unwrap();
        assert!(format.prose());
        assert_eq!(
            format.prompt(&chat),
            "Reader: What should I read?\n\nYou: Try a mystery.\n\nReader: And after that?"
        );
        assert!(!format.instructions(&chat).contains("numbered passages"));
    }
}
