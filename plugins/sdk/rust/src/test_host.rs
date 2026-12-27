pub(crate) mod backups;
mod facts;
pub(crate) mod folders;
mod http;
pub(crate) mod imports;
pub(crate) mod media;
mod music;
pub(crate) mod records;
pub(crate) mod service;
mod video;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub use backups::{Keeper, StandIn};
pub use folders::TestFolder;
pub use http::{Recorded, Sent};
pub use music::Listener;
pub use service::{ServiceAnswer, ServiceFault, ServiceSent, ServiceSession};

use crate::folders::Progress;
use crate::manifest::Manifest;
use crate::records::Entry;
use crate::{
    Audio, BookFacts, BookQuery, Caller, Contributions, HookFailure, MetadataCandidate, Method, Passage, Plugin,
    Question, ReaderEvent, Request, Response, SpeechFailure, SpeechRequest, Summary, ViewAction, ViewNode, ViewRequest,
    Voice, Word, contribution_problems, match_path,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Logged {
    Info(String),
    Warn(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    NotFound,
    OwnerRequired,
    Failed(String),
}

pub(crate) struct State {
    pub(crate) manifest: Manifest,
    pub(crate) caller: Option<Caller>,
    pub(crate) settings: BTreeMap<String, String>,
    pub(crate) storage: BTreeMap<String, String>,
    pub(crate) books: BTreeMap<String, BookFacts>,
    pub(crate) clock: i64,
    pub(crate) recorded: Vec<Recorded>,
    pub(crate) sent: Vec<Sent>,
    pub(crate) logs: Vec<Logged>,
    pub(crate) sleeps: Vec<u32>,
    service: service::Recordings,
    backups: backups::Backups,
    destination: String,
    folders: Vec<TestFolder>,
    open: Rc<()>,
    progress: BTreeMap<String, Progress>,
    records: records::Lists,
}

impl State {
    pub(crate) fn manifest(&self) -> &Manifest {
        &self.manifest
    }
}

#[expect(
    clippy::panic,
    reason = "the test host fails the plugin's test where the server would refuse the plugin or trap"
)]
pub(crate) fn fail(message: String) -> ! {
    std::panic::panic_any(message)
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<RefCell<State>>>> = const { RefCell::new(None) };
}

pub(crate) fn current<R>(use_state: impl FnOnce(&mut State) -> R) -> R {
    let state = CURRENT.with(|current| current.borrow().clone()).unwrap_or_else(|| {
        fail("wordperch_plugin: host imports work only in a component or inside a TestHost call (TestHost::run)".into())
    });
    let mut state = state.borrow_mut();
    use_state(&mut state)
}

pub(crate) fn if_current(use_state: impl FnOnce(&mut State)) {
    if let Some(state) = CURRENT.with(|current| current.borrow().clone()) {
        use_state(&mut state.borrow_mut());
    }
}

struct Started<P> {
    plugin: P,
    contributions: Result<Contributions, String>,
}

pub struct TestHost<P> {
    state: Rc<RefCell<State>>,
    instances: RefCell<BTreeMap<String, Rc<Started<P>>>>,
}

impl<P> std::fmt::Debug for TestHost<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestHost").finish_non_exhaustive()
    }
}

struct Restore(Option<Rc<RefCell<State>>>, Option<Caller>, Rc<RefCell<State>>);

impl Drop for Restore {
    fn drop(&mut self) {
        self.2.borrow_mut().caller = self.1.take();
        CURRENT.with(|current| *current.borrow_mut() = self.0.take());
    }
}

impl<P: Plugin + Default> TestHost<P> {
    pub fn new(manifest: &str) -> Self {
        let manifest = Manifest::parse(manifest).unwrap_or_else(|problem| fail(format!("plugin.json: {problem}")));
        let problems = manifest.problems();
        assert!(
            problems.is_empty(),
            "the server would refuse plugin.json: {}",
            problems.join("; ")
        );
        let state = State {
            manifest,
            caller: None,
            settings: BTreeMap::new(),
            storage: BTreeMap::new(),
            books: BTreeMap::new(),
            clock: 1_700_000_000,
            recorded: Vec::new(),
            sent: Vec::new(),
            logs: Vec::new(),
            sleeps: Vec::new(),
            service: service::Recordings::default(),
            backups: backups::Backups::default(),
            destination: String::new(),
            folders: Vec::new(),
            open: Rc::default(),
            progress: BTreeMap::new(),
            records: records::Lists::new(),
        };
        Self {
            state: Rc::new(RefCell::new(state)),
            instances: RefCell::default(),
        }
    }

    #[must_use]
    pub fn with_setting(self, key: &str, value: &str) -> Self {
        self.state.borrow_mut().settings.insert(key.into(), value.into());
        self
    }

    #[must_use]
    pub fn with_storage(self, key: &str, value: &str) -> Self {
        self.state.borrow_mut().storage.insert(key.into(), value.into());
        self
    }

    #[must_use]
    pub fn with_book(self, book: BookFacts) -> Self {
        self.state.borrow_mut().books.insert(book.id.clone(), book);
        self
    }

    #[must_use]
    pub fn with_answer(self, answer: Recorded) -> Self {
        self.record(answer);
        self
    }

    #[must_use]
    pub fn with_service_answer(self, answer: ServiceAnswer) -> Self {
        self.state.borrow_mut().service.answers.push(answer);
        self
    }

    #[must_use]
    pub fn with_service_session(self, session: ServiceSession) -> Self {
        self.state.borrow_mut().service.sessions.push(session);
        self
    }

    #[must_use]
    pub fn with_service_fault(self, fault: ServiceFault) -> Self {
        self.state.borrow_mut().service.fault = Some(fault);
        self
    }

    #[must_use]
    pub fn with_destination(self, id: &str) -> Self {
        id.clone_into(&mut self.state.borrow_mut().destination);
        self
    }

    #[must_use]
    pub fn with_folder(self, folder: TestFolder) -> Self {
        self.set_folder(folder);
        self
    }

    pub fn set_folder(&self, folder: TestFolder) {
        self.remove_folder(folder.id());
        self.state.borrow_mut().folders.push(folder);
    }

    pub fn remove_folder(&self, id: &str) {
        let mut state = self.state.borrow_mut();
        state.folders.retain(|folder| folder.id() != id);
        state.progress.remove(id);
    }

    pub fn holds(&self, folder: &str, path: &str, stamp: &str) -> bool {
        let state = self.state.borrow();
        state
            .folders
            .iter()
            .any(|one| one.id() == folder && one.holds(path, stamp))
    }

    pub fn progress(&self, folder: &str) -> Option<Progress> {
        self.state.borrow().progress.get(folder).copied()
    }

    pub fn records(&self, list: &str) -> Vec<Entry> {
        records::sorted(&self.state.borrow(), list)
    }

    pub fn destination(&self) -> String {
        self.state.borrow().destination.clone()
    }

    pub fn manifest(&self) -> Manifest {
        self.state.borrow().manifest.clone()
    }

    pub fn service_sent(&self) -> Vec<ServiceSent> {
        self.state.borrow().service.sent.clone()
    }

    pub fn record(&self, answer: Recorded) {
        self.state.borrow_mut().recorded.push(answer);
    }

    pub fn set_clock(&self, seconds: i64) {
        self.state.borrow_mut().clock = seconds;
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) {
        let mut state = self.state.borrow_mut();
        match value {
            Some(value) => state.settings.insert(key.into(), value.into()),
            None => state.settings.remove(key),
        };
    }

    pub fn storage(&self) -> BTreeMap<String, String> {
        self.state.borrow().storage.clone()
    }

    pub fn logs(&self) -> Vec<Logged> {
        self.state.borrow().logs.clone()
    }

    pub fn sent(&self) -> Vec<Sent> {
        self.state.borrow().sent.clone()
    }

    pub fn sleeps(&self) -> Vec<u32> {
        self.state.borrow().sleeps.clone()
    }

    pub fn run<R>(&self, caller: Option<&Caller>, body: impl FnOnce() -> R) -> R {
        let previous = CURRENT.with(|current| current.borrow_mut().replace(Rc::clone(&self.state)));
        let previous_caller = std::mem::replace(&mut self.state.borrow_mut().caller, caller.cloned());
        let _restore = Restore(previous, previous_caller, Rc::clone(&self.state));
        body()
    }

    fn instance(&self, caller: Option<&Caller>) -> Rc<Started<P>> {
        let key = match caller {
            None => "plugin".to_owned(),
            Some(caller) if caller.is_owner() => "owner".to_owned(),
            Some(caller) => format!("reader {}", caller.reader_id.as_deref().unwrap_or_default()),
        };
        if let Some(started) = self.instances.borrow().get(&key) {
            return Rc::clone(started);
        }
        let plugin = P::default();
        let contributions = self.run(caller, || plugin.start()).and_then(|contributions| {
            let problems = contribution_problems(self.state.borrow().manifest(), &contributions);
            if problems.is_empty() {
                Ok(contributions)
            } else {
                Err(problems.join(" "))
            }
        });
        let started = Rc::new(Started { plugin, contributions });
        self.instances.borrow_mut().insert(key, Rc::clone(&started));
        started
    }

    fn on<R>(&self, caller: Option<&Caller>, body: impl FnOnce(&P, &Contributions) -> R) -> R {
        let started = self.instance(caller);
        let contributions = started
            .contributions
            .as_ref()
            .unwrap_or_else(|e| fail(format!("Could not start: {e}")));
        self.run(caller, || body(&started.plugin, contributions))
    }

    pub fn start(&self) -> Result<Contributions, String> {
        self.instance(None).contributions.clone()
    }

    pub fn restart(&self) {
        for (_, started) in std::mem::take(&mut *self.instances.borrow_mut()) {
            self.run(None, || started.plugin.stop());
        }
    }
}

impl<P: Plugin + Default> TestHost<P> {
    pub fn call(&self, caller: &Caller, method: Method, path: &str) -> Result<Response, CallError> {
        self.call_with_body(caller, method, path, None)
    }

    pub fn call_with_body(
        &self,
        caller: &Caller,
        method: Method,
        path: &str,
        body: Option<&str>,
    ) -> Result<Response, CallError> {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let endpoints = self.on(Some(caller), |_, contributions| contributions.endpoints.clone());
        let (endpoint, parameters) = endpoints
            .iter()
            .filter(|e| e.method == method)
            .find_map(|e| match_path(&e.path, path).map(|parameters| (e, parameters)))
            .ok_or(CallError::NotFound)?;
        if endpoint.access == crate::Access::Owner && !caller.is_owner() {
            return Err(CallError::OwnerRequired);
        }
        let mut request = Request::new(method, &endpoint.path, caller.clone());
        request.path_parameters = parameters;
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            request = request.with_query(name, value);
        }
        request.body = body.map(str::to_owned);
        let mut response = self.handle(request).map_err(CallError::Failed)?;
        if !(200..=599).contains(&response.status) {
            response.status = 200;
        }
        Ok(response)
    }

    pub fn handle(&self, request: Request) -> Result<Response, String> {
        let caller = request.caller.clone();
        self.on(Some(&caller), |plugin, _| plugin.handle(request))
    }

    pub fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let caller = request.caller.clone();
        self.on(Some(&caller), |plugin, _| plugin.render(view, request))
    }

    pub fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        let caller = action.request.caller.clone();
        self.on(Some(&caller), |plugin, _| plugin.act(view, action))
    }

    pub fn problems(&self, view: &str, node: &ViewNode) -> Vec<String> {
        let actions = self.on(None, |_, contributions| {
            let declared = contributions.views.iter().find(|v| v.id == view);
            declared
                .unwrap_or_else(|| fail(format!("the plugin declares no view {view}")))
                .actions
                .clone()
        });
        node.problems(&actions.iter().map(String::as_str).collect::<Vec<_>>())
    }

    pub fn deliver(&self, hook: &str, event: ReaderEvent) -> Result<(), HookFailure> {
        self.on(None, |plugin, _| plugin.deliver(hook, event))
    }

    pub fn deliver_in(&self, chapter: &str, hook: &str, event: ReaderEvent) -> Result<(), HookFailure> {
        crate::event_chapters::told(event.id.clone(), chapter.to_owned());
        self.deliver(hook, event)
    }

    pub fn lookup(&self, source: &str, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        self.on(None, |plugin, _| plugin.lookup(source, query))
    }

    pub fn voices(&self) -> Result<Vec<Voice>, SpeechFailure> {
        self.on(None, |plugin, _| plugin.voices())
    }

    pub fn speak(&self, request: SpeechRequest) -> Result<(Audio, Vec<Vec<u8>>), SpeechFailure> {
        self.on(None, |plugin, _| {
            let mut reading = plugin.speak(request)?;
            let mut parts = Vec::new();
            while let Some(part) = reading.next()? {
                parts.push(part);
            }
            Ok((reading.audio(), parts))
        })
    }

    pub fn word_times(&self, request: SpeechRequest) -> Result<Option<Vec<Word>>, SpeechFailure> {
        self.on(None, |plugin, _| {
            let mut reading = plugin.speak(request)?;
            let mut words = Vec::new();
            while reading.next()?.is_some() {
                words.extend(reading.words());
            }
            words.extend(reading.words());
            Ok(reading.tells_words().then_some(words))
        })
    }

    pub fn tick(&self, schedule: &str) -> Result<(), String> {
        self.on(None, |plugin, _| plugin.tick(schedule))
    }

    pub fn assistant_ready(&self, assistant: &str) -> bool {
        self.on(None, |plugin, _| plugin.assistant_ready(assistant))
    }

    pub fn study_question(&self, assistant: &str, passage: Passage) -> Result<Question, String> {
        self.on(None, |plugin, _| plugin.study_question(assistant, passage))
    }

    pub fn chapter_summary(&self, assistant: &str, passage: Passage, language: &str) -> Result<Summary, String> {
        self.on(None, |plugin, _| plugin.chapter_summary(assistant, passage, language))
    }
}
