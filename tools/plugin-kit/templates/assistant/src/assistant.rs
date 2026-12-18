//! The reading assistant: study questions and chapter summaries from a [`Model`]. The server passes one passage at a
//! time, after the owner's grants and the reader's consent, and checks every quote against the passage again. The
//! assistant never sees the reader, the book's other text or the library.

use serde_json::{Map, Value, json};
use wordperch_plugin::text::{blank, trim};
use wordperch_plugin::{Passage, Question, Summary};

/// The assistant's id: lowercase letters, digits and dashes, up to 40.
pub(crate) const ID: &str = "__name__";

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

/// A model that needs no service: it quotes the passage's first sentence. It keeps the plugin working end to end
/// while the real client is written. Replace it; never ship it.
pub(crate) struct StandInModel;

impl Model for StandInModel {
    fn name(&self) -> String {
        "stand-in-1".into()
    }

    fn ready(&self) -> bool {
        true
    }

    fn complete(&self, _instructions: &str, passage: &str) -> Result<String, Unreachable> {
        let sentence = first_sentence(passage);
        let reply = json!({
            "question": format!("What happens when {sentence}?"),
            "summary": format!("This part begins: {sentence}."),
            "quote": sentence,
        });
        Ok(reply.to_string())
    }
}

/// The passage up to its first full stop, trimmed.
fn first_sentence(passage: &str) -> &str {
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

/// A text field of the reply, trimmed; empty when it is missing or not text.
fn text(reply: &Map<String, Value>, key: &str) -> String {
    match reply.get(key) {
        Some(Value::String(content)) => trim(content).to_owned(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Synthetic text only: never a real book's.
    const TEXT: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";

    fn passage(text: &str) -> Passage {
        Passage {
            href: "chapter-1.xhtml".into(),
            text: text.into(),
        }
    }

    /// The stand-in model, which can also go offline or answer something else.
    struct Steered {
        offline: bool,
        reply: Option<&'static str>,
        calls: Cell<u32>,
    }

    impl Steered {
        fn new() -> Self {
            Self {
                offline: false,
                reply: None,
                calls: Cell::new(0),
            }
        }
    }

    impl Model for Steered {
        fn name(&self) -> String {
            StandInModel.name()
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
                None => StandInModel.complete(instructions, passage),
            }
        }
    }

    #[test]
    fn a_study_question_and_a_summary_quote_the_passage_exactly() {
        let assistant = Assistant::new(Steered::new());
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
        assert_eq!(assistant.model.calls.get(), 3, "one model call each");
    }

    #[test]
    fn an_unreachable_model_is_not_ready_and_fails_without_the_passage() {
        let mut model = Steered::new();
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
            let mut model = Steered::new();
            model.reply = Some(reply);
            let failure = Assistant::new(model).study_question(&passage(TEXT)).unwrap_err();
            assert_eq!(failure, refusal, "{reply}");
            assert!(!failure.contains("Mara"), "a failure never repeats the passage");
        }
    }
}
