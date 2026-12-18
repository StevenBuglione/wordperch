//! Hello Assistant as a reading assistant (Kotlin's `HelloAssistantAssistant` and `HelloAssistantModel`): study
//! questions and chapter summaries from a [`Model`]. The server passes one passage at a time, after the owner's grants
//! and the reader's consent, and checks every quote against the passage again. This never sees the reader, the book's
//! other text or the library.

use serde_json::{Map, Value, json};
use wordperch_plugin::text::{blank, trim};
use wordperch_plugin::{Passage, Question, Summary};

/// The assistant's id: lowercase letters, digits and dashes, up to 40.
pub(crate) const ID: &str = "hello-assistant";

/// The model can't be reached.
#[derive(Debug)]
pub(crate) struct Unreachable;

/// The model the assistant runs on, reduced to the one call it needs: answer `instructions` about `passage` with one
/// JSON object.
pub(crate) trait Model {
    /// The model's name as receipts show it, such as `llama3.1:8b`.
    fn name(&self) -> String;
    /// Whether the model answers right now.
    fn ready(&self) -> bool;
    /// One JSON object with the fields `instructions` asks for.
    fn complete(&self, instructions: &str, passage: &str) -> Result<String, Unreachable>;
}

/// A model that needs no service: it quotes the passage's first sentence. It keeps the plugin working end to end while
/// the real client is written.
pub(crate) struct FirstSentence;

impl Model for FirstSentence {
    fn name(&self) -> String {
        "first-sentence-1".into()
    }

    fn ready(&self) -> bool {
        true
    }

    fn complete(&self, _instructions: &str, passage: &str) -> Result<String, Unreachable> {
        let sentence = first_sentence(passage);
        let reply = json!({
            "meaning": format!("In plain words: {sentence}."),
            "evidence": sentence,
            "answer": sentence,
            "because": format!("The passage says so: {sentence}."),
            "question": format!("What happens when {sentence}?"),
            "quote": sentence,
            "summary": format!("This part begins: {sentence}."),
        });
        Ok(reply.to_string())
    }
}

/// Kotlin's `passage.trim().substringBefore(". ").removeSuffix(".").trim()`.
pub(crate) fn first_sentence(passage: &str) -> &str {
    let text = trim(passage);
    let text = text.split_once(". ").map_or(text, |(before, _)| before);
    trim(text.strip_suffix('.').unwrap_or(text))
}

pub(crate) struct Assistant<M> {
    model: M,
}

impl<M: Model> Assistant<M> {
    pub(crate) fn new(model: M) -> Self {
        Self { model }
    }

    pub(crate) fn ready(&self) -> bool {
        self.model.ready()
    }

    pub(crate) fn study_question(&self, passage: &Passage) -> Result<Question, String> {
        let reply = self.ask(
            "Write one study question about the passage. Reply with JSON: question, and quote copied exactly from the passage.",
            passage,
        )?;
        Ok(Question {
            question: text(&reply, "question"),
            quote: grounded(text(&reply, "quote"), passage)?,
        })
    }

    pub(crate) fn chapter_summary(&self, passage: &Passage, language: &str) -> Result<Summary, String> {
        let instructions = format!(
            "Summarise the passage in the language '{language}'. Reply with JSON: summary, and quote copied exactly from the passage."
        );
        let reply = self.ask(&instructions, passage)?;
        Ok(Summary {
            summary: text(&reply, "summary"),
            quote: grounded(text(&reply, "quote"), passage)?,
        })
    }

    /// The model's reply as an object. The errors never carry the passage or the model's output.
    fn ask(&self, instructions: &str, passage: &Passage) -> Result<Map<String, Value>, String> {
        let reply = self
            .model
            .complete(instructions, &passage.text)
            .map_err(|Unreachable| "The model is unreachable".to_owned())?;
        match serde_json::from_str(&reply) {
            Ok(Value::Object(fields)) => Ok(fields),
            _ => Err("The model's reply was not a JSON object".into()),
        }
    }
}

/// A quote must appear in the passage word for word; the server drops anything else, so it is refused here first.
fn grounded(quote: String, passage: &Passage) -> Result<String, String> {
    if blank(&quote) || !passage.text.contains(&quote) {
        return Err("The model quoted something the passage doesn't say".into());
    }
    Ok(quote)
}

/// A field's text, trimmed, as Kotlin's `jsonPrimitive.contentOrNull` reads it: a string's content, a number's or a
/// boolean's literal; empty for null, an object, a list or a missing field.
fn text(reply: &Map<String, Value>, key: &str) -> String {
    let content = match reply.get(key) {
        Some(Value::String(content)) => content.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    };
    trim(&content).to_owned()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const TEXT: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";

    fn passage(text: &str) -> Passage {
        Passage {
            href: "chapter-1.xhtml".into(),
            text: text.into(),
        }
    }

    /// The first-sentence model, which can go offline or answer something else.
    struct StandIn {
        offline: bool,
        reply: Option<&'static str>,
        calls: Cell<u32>,
    }

    impl StandIn {
        fn new() -> Self {
            Self {
                offline: false,
                reply: None,
                calls: Cell::new(0),
            }
        }
    }

    impl Model for StandIn {
        fn name(&self) -> String {
            FirstSentence.name()
        }

        fn ready(&self) -> bool {
            !self.offline
        }

        fn complete(&self, instructions: &str, passage: &str) -> Result<String, Unreachable> {
            if self.offline {
                return Err(Unreachable);
            }
            self.calls.set(self.calls.get() + 1);
            match self.reply {
                Some(reply) => Ok(reply.into()),
                None => FirstSentence.complete(instructions, passage),
            }
        }
    }

    #[test]
    fn a_study_question_and_a_summary_quote_the_passage_exactly() {
        let assistant = Assistant::new(StandIn::new());
        let question = assistant.study_question(&passage(TEXT)).expect("a question");
        assert_eq!(
            question.question,
            "What happens when Mara left the old iron key with Jory beside the river?"
        );
        assert_eq!(question.quote, "Mara left the old iron key with Jory beside the river");
        for language in ["en", "es"] {
            let summary = assistant.chapter_summary(&passage(TEXT), language).expect("a summary");
            assert!(TEXT.contains(&summary.quote) && !summary.summary.is_empty());
        }
        assert!(assistant.ready());
    }

    #[test]
    fn an_unreachable_model_is_not_ready_and_fails_without_the_passage() {
        let mut model = StandIn::new();
        model.offline = true;
        let assistant = Assistant::new(model);
        assert!(!assistant.ready());
        let failure = assistant.study_question(&passage(TEXT)).unwrap_err();
        assert_eq!(failure, "The model is unreachable");
        assert!(!failure.contains("Mara"));
    }

    #[test]
    fn an_invented_quote_or_a_reply_that_isnt_an_object_is_refused() {
        for (reply, refusal) in [
            (
                r#"{"question":"Why?","quote":"words that are not there"}"#,
                "The model quoted something the passage doesn't say",
            ),
            (
                r#"{"question":"Why?","quote":"  "}"#,
                "The model quoted something the passage doesn't say",
            ),
            (
                r#"{"question":"Why?","quote":["Mara"]}"#,
                "The model quoted something the passage doesn't say",
            ),
            ("[]", "The model's reply was not a JSON object"),
            ("Mara left", "The model's reply was not a JSON object"),
        ] {
            let mut model = StandIn::new();
            model.reply = Some(reply);
            assert_eq!(
                Assistant::new(model).study_question(&passage(TEXT)).unwrap_err(),
                refusal,
                "{reply}"
            );
        }
    }

    #[test]
    fn the_first_sentence_is_kotlins() {
        assert_eq!(first_sentence("  One. Two. "), "One");
        assert_eq!(first_sentence("Only one."), "Only one");
        assert_eq!(first_sentence("\u{a0}No stop\u{1f}"), "No stop");
        let mut model = StandIn::new();
        model.reply = Some(r#"{"question":7,"quote":" Mara left "}"#);
        let question = Assistant::new(model)
            .study_question(&passage(TEXT))
            .expect("a question");
        assert_eq!(
            (question.question.as_str(), question.quote.as_str()),
            ("7", "Mara left")
        );
    }
}
