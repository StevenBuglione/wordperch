use crate::bindings::exports::wordperch::plugin as exports;
use crate::{
    BookQuery, Contributions, HookFailure, MetadataCandidate, Passage, Question, ReaderEvent, Reading, Request,
    Response, SpeechFailure, SpeechRequest, Summary, ViewAction, ViewNode, ViewRequest, Voice,
};

pub trait Plugin {
    fn start(&self) -> Result<Contributions, String>;

    fn stop(&self) {}

    fn handle(&self, request: Request) -> Result<Response, String> {
        Err(format!(
            "no handler for {} {}",
            crate::router::method_name(request.method),
            request.path
        ))
    }

    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        drop((view, request));
        Ok(None)
    }

    fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        drop((view, action));
        Ok(None)
    }

    fn deliver(&self, hook: &str, event: ReaderEvent) -> Result<(), HookFailure> {
        drop(event);
        Err(HookFailure {
            message: format!("The plugin has no hook {hook}."),
            retry: false,
            retry_after_seconds: None,
        })
    }

    fn lookup(&self, source: &str, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        drop((source, query));
        Ok(Vec::new())
    }

    fn assistant_ready(&self, assistant: &str) -> bool {
        let _ = assistant;
        false
    }

    fn study_question(&self, assistant: &str, passage: Passage) -> Result<Question, String> {
        drop(passage);
        Err(format!("no assistant {assistant}"))
    }

    fn chapter_summary(&self, assistant: &str, passage: Passage, language: &str) -> Result<Summary, String> {
        drop((passage, language));
        Err(format!("no assistant {assistant}"))
    }

    fn voices(&self) -> Result<Vec<Voice>, SpeechFailure> {
        Err(SpeechFailure::Unavailable)
    }

    fn speak(&self, request: SpeechRequest) -> Result<Box<dyn Reading>, SpeechFailure> {
        drop(request);
        Err(SpeechFailure::Unavailable)
    }

    fn tick(&self, schedule: &str) -> Result<(), String> {
        let _ = schedule;
        Ok(())
    }
}

#[doc(hidden)]
pub trait Exports: 'static {
    type Plugin: Plugin;
    fn with<R>(call: impl FnOnce(&Self::Plugin) -> R) -> R;
}

impl<T: Exports> exports::plugin::Guest for T {
    fn start() -> Result<Contributions, String> {
        T::with(Plugin::start)
    }

    fn stop() {
        T::with(Plugin::stop);
    }
}

impl<T: Exports> exports::endpoints::Guest for T {
    fn handle(request: Request) -> Result<Response, String> {
        T::with(|plugin| plugin.handle(request))
    }
}

impl<T: Exports> exports::views::Guest for T {
    fn render(view: String, request: ViewRequest) -> Result<Option<String>, String> {
        T::with(|plugin| plugin.render(&view, request)).map(|tree| tree.map(|node| node.to_json()))
    }

    fn act(view: String, action: ViewAction) -> Result<Option<String>, String> {
        T::with(|plugin| plugin.act(&view, action)).map(|tree| tree.map(|node| node.to_json()))
    }
}

impl<T: Exports> exports::hooks::Guest for T {
    fn deliver(hook: String, event: ReaderEvent) -> Result<(), HookFailure> {
        T::with(|plugin| plugin.deliver(&hook, event))
    }
}

impl<T: Exports> exports::metadata::Guest for T {
    fn lookup(source: String, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        T::with(|plugin| plugin.lookup(&source, query))
    }
}

impl<T: Exports> exports::assistants::Guest for T {
    fn ready(assistant: String) -> bool {
        T::with(|plugin| plugin.assistant_ready(&assistant))
    }

    fn study_question(assistant: String, passage: Passage) -> Result<Question, String> {
        T::with(|plugin| plugin.study_question(&assistant, passage))
    }

    fn chapter_summary(assistant: String, passage: Passage, language: String) -> Result<Summary, String> {
        T::with(|plugin| plugin.chapter_summary(&assistant, passage, &language))
    }
}

impl<T: Exports> exports::schedules::Guest for T {
    fn tick(name: String) -> Result<(), String> {
        T::with(|plugin| plugin.tick(&name))
    }
}
