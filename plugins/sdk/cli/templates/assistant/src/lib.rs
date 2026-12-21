mod assistant;
mod views;

use assistant::{Assistant, Model, StandInModel};
use wordperch_plugin::{
    Access, Contributions, Destination, Passage, Plugin, Question, Summary, ViewAction, ViewNode, ViewRequest, ViewSlot,
};

#[derive(Default)]
struct __Name__;

impl __Name__ {
    fn assistant(id: &str) -> Result<Assistant<StandInModel>, String> {
        if id == assistant::ID {
            Ok(Assistant::new(StandInModel))
        } else {
            Err(format!("no assistant {id}"))
        }
    }
}

impl Plugin for __Name__ {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default()
            .reading_assistant(assistant::ID, &StandInModel.name(), Destination::Local)
            .view(
                views::SETTINGS,
                ViewSlot::Settings,
                Access::Reader,
                &views::SETTINGS_ACTIONS,
            ))
    }

    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        views::render(view, &request)
    }

    fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        views::act(view, &action)
    }

    fn assistant_ready(&self, id: &str) -> bool {
        Self::assistant(id).is_ok_and(|assistant| assistant.ready())
    }

    fn study_question(&self, id: &str, passage: Passage) -> Result<Question, String> {
        Self::assistant(id)?.study_question(&passage)
    }

    fn chapter_summary(&self, id: &str, passage: Passage, language: &str) -> Result<Summary, String> {
        Self::assistant(id)?.chapter_summary(&passage, language)
    }
}

wordperch_plugin::export!(__Name__);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;
    use wordperch_plugin::{Passage, manifest};

    use super::{__Name__, assistant};

    const MANIFEST: &str = include_str!("../plugin.json");

    fn host() -> TestHost<__Name__> {
        TestHost::new(MANIFEST)
    }

    wordperch_plugin::reading_assistant_contract!(host);

    #[test]
    fn the_server_gets_a_question_that_quotes_the_passage() {
        let host = host();
        let contributions = host.start().expect("it starts");
        assert_eq!(contributions.reading_assistants.len(), 1);
        assert!(host.assistant_ready(assistant::ID));
        let passage = Passage {
            href: "chapter-1.xhtml".into(),
            text: "Mara left the key beside the river. Then she walked home.".into(),
        };
        let question = host.study_question(assistant::ID, passage.clone()).expect("a question");
        assert!(passage.text.contains(&question.quote), "{question:?}");
        assert!(!host.assistant_ready("another-assistant"));
        assert!(host.study_question("another-assistant", passage).is_err());
    }

    #[test]
    fn the_manifest_passes_the_kits_check() {
        let (manifest, report) = manifest::check(MANIFEST);
        assert!(report.ok(), "{report:?}");
        let manifest = manifest.expect("a manifest");
        assert_eq!(manifest.id, "__name__");
        assert!(manifest.asks(manifest::TEXT_READ) && manifest.asks(manifest::STORAGE));
    }
}
