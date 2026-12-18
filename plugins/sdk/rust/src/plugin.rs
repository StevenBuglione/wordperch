//! The [`Plugin`] trait and the component exports [`export!`](crate::export) builds from it.

use crate::bindings::exports::wordperch::plugin as exports;
use crate::{
    BookQuery, Contributions, HookFailure, MetadataCandidate, Passage, Question, ReaderEvent, Request, Response,
    Summary, ViewAction, ViewNode, ViewRequest,
};

/// A WordPerch plugin. Only [`start`](Plugin::start) is required: every other call has an empty answer by default,
/// so a plugin writes only the calls for what it contributes.
///
/// The server calls these on the instance for the caller: each reader (a display acts as its reader) and the owner
/// have their own instance, and calls with no caller (schedules, metadata lookups, hooks) go to the plugin's own.
/// Instances can be dropped and started again at any time, so keep what must last in [`storage`](crate::storage).
pub trait Plugin {
    /// Lists everything the plugin contributes. The server checks it as a whole (see
    /// [`contribution_problems`](crate::contribution_problems)); an error leaves the plugin failed with "Could not
    /// start: <error>".
    fn start(&self) -> Result<Contributions, String>;

    /// Called before the server drops the instance, when it can.
    fn stop(&self) {}

    /// Answers a call to one of the plugin's endpoints. `request.path` is the declared path that matched, such as
    /// `hello/{name}`. An error is sent as 502 `plugin_failed`.
    ///
    /// The default refuses every call: a plugin that declares endpoints answers them here, for example with
    /// [`Router::handle`](crate::Router::handle).
    fn handle(&self, request: Request) -> Result<Response, String> {
        Err(format!(
            "no handler for {} {}",
            crate::router::method_name(request.method),
            request.path
        ))
    }

    /// The tree of the view with this id for this request, or none to show nothing. The default shows nothing.
    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let _ = (view, request);
        Ok(None)
    }

    /// Runs one of the view's declared actions and returns its tree as it is now. The default changes nothing and
    /// shows nothing.
    fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        let _ = (view, action);
        Ok(None)
    }

    /// Delivers a reader's event to a hook. The default refuses it for good.
    fn deliver(&self, hook: &str, event: ReaderEvent) -> Result<(), HookFailure> {
        let _ = event;
        Err(HookFailure {
            message: format!("The plugin has no hook {hook}."),
            retry: false,
            retry_after_seconds: None,
        })
    }

    /// Book details from a metadata source. The default finds nothing.
    fn lookup(&self, source: &str, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        let _ = (source, query);
        Ok(Vec::new())
    }

    /// Whether a reading assistant can answer now. The default is not ready.
    fn assistant_ready(&self, assistant: &str) -> bool {
        let _ = assistant;
        false
    }

    /// A study question about a passage. The default has no assistant.
    fn study_question(&self, assistant: &str, passage: Passage) -> Result<Question, String> {
        let _ = passage;
        Err(format!("no assistant {assistant}"))
    }

    /// A chapter summary in `language`. The default has no assistant.
    fn chapter_summary(&self, assistant: &str, passage: Passage, language: &str) -> Result<Summary, String> {
        let _ = (passage, language);
        Err(format!("no assistant {assistant}"))
    }

    /// Runs the scheduled work named in [`start`](Plugin::start). The default does nothing.
    fn tick(&self, schedule: &str) -> Result<(), String> {
        let _ = schedule;
        Ok(())
    }
}

/// The instance's plugin value, which [`export!`](crate::export) defines for the plugin's type.
#[doc(hidden)]
pub trait Exports: 'static {
    type Plugin: Plugin;
    fn with<R>(call: impl FnOnce(&Self::Plugin) -> R) -> R;
}

impl<T: Exports> exports::plugin::Guest for T {
    fn start() -> Result<Contributions, String> {
        T::with(|plugin| plugin.start())
    }

    fn stop() {
        T::with(|plugin| plugin.stop());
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
