mod assistant;
mod views;

use assistant::{Assistant, FirstSentence, Model};
use wordperch_plugin::{
    Access, Contributions, Destination, Passage, Plugin, Question, Summary, ViewAction, ViewNode, ViewRequest, ViewSlot,
};

#[derive(Default)]
struct HelloAssistant;

impl HelloAssistant {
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
