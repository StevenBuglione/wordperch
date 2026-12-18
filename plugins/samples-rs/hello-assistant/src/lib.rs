//! The Hello Assistant sample (#269), the plugin kit's reading assistant template rewritten on the `wordperch-plugin`
//! SDK. It behaves as the Kotlin sample in `plugins/samples/hello-assistant` does:
//!
//! - a reading assistant, `hello-assistant`, that writes study questions and chapter summaries on a model that runs on
//!   the owner's server ([`assistant`]), quoting the passage word for word;
//! - three views ([`views`]): a page in Settings → Plugins, a card on a book's Details and a sheet in the reader's More
//!   menu, each keeping a reader's choices under their own `reader/<id>/` keys, exactly the rows Kotlin's wrote.

mod assistant;
mod views;

use assistant::{Assistant, FirstSentence, Model};
use wordperch_plugin::{
    Access, Contributions, Destination, Passage, Plugin, Question, Summary, ViewAction, ViewNode, ViewRequest, ViewSlot,
};

#[derive(Default)]
struct HelloAssistant;

impl HelloAssistant {
    /// The assistant on its model. Replace [`FirstSentence`] with a client for the real model.
    fn assistant(&self, id: &str) -> Result<Assistant<FirstSentence>, String> {
        if id == assistant::ID {
            Ok(Assistant::new(FirstSentence))
        } else {
            Err(format!("no assistant {id}"))
        }
    }
}

impl Plugin for HelloAssistant {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default()
            .reading_assistant(assistant::ID, &FirstSentence.name(), Destination::Local)
            .view(
                views::SETTINGS,
                ViewSlot::Settings,
                Access::Reader,
                &["summaries", "depth"],
            )
            .view(views::BOOK, ViewSlot::BookDetail, Access::Reader, &["study"])
            .view(views::READER, ViewSlot::Reader, Access::Reader, &["review"]))
    }

    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        views::render(view, &request)
    }

    fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        views::act(view, &action)
    }

    fn assistant_ready(&self, id: &str) -> bool {
        self.assistant(id).is_ok_and(|assistant| assistant.ready())
    }

    fn study_question(&self, id: &str, passage: Passage) -> Result<Question, String> {
        self.assistant(id)?.study_question(&passage)
    }

    fn chapter_summary(&self, id: &str, passage: Passage, language: &str) -> Result<Summary, String> {
        self.assistant(id)?.chapter_summary(&passage, language)
    }
}

wordperch_plugin::export!(HelloAssistant);
