//! A stand-in for the server, for a plugin's native unit tests (`cargo test`, no WebAssembly): it makes the calls the
//! server makes, through the same [`Plugin`] methods the component exports, and answers the plugin's imports from
//! fake settings, storage, books and a clock, and from HTTP answers the test recorded. Nothing reaches the network:
//! a request with no recorded answer fails the test.
//!
//! It applies the server's rules: the plugin gets exactly the permissions its manifest asks for, an import it wasn't
//! granted panics (the server stops the plugin there), `start`'s contributions are checked, and each caller (a
//! reader, the owner, or the plugin itself for calls with no caller) gets its own instance of the plugin.
//!
//! ```ignore
//! let host = TestHost::<Greeter>::new(include_str!("../plugin.json"));
//! let answer = host.call(&Caller::reader("r1"), Method::Get, "hello/Ada").unwrap();
//! assert_eq!(answer.body.as_deref(), Some(r#"{"greeting":"Hello, Ada","calls":1}"#));
//! assert_eq!(host.storage()["calls"], "1");
//! ```

mod http;
pub(crate) mod imports;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub use http::{Recorded, Sent};

use crate::manifest::Manifest;
use crate::{
    BookFacts, BookQuery, Caller, Contributions, HookFailure, MetadataCandidate, Method, Passage, Plugin, Question,
    ReaderEvent, Request, Response, Summary, ViewAction, ViewNode, ViewRequest, contribution_problems, match_path,
};

/// A line the plugin logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Logged {
    Info(String),
    Warn(String),
}

/// Why [`TestHost::call`] got no answer from the plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    /// No declared endpoint has this method and path: the server answers 404.
    NotFound,
    /// The endpoint is the owner's and a reader called it: the server answers 403 `owner_required`.
    OwnerRequired,
    /// The plugin answered with an error: the server answers 502 `plugin_failed`.
    Failed(String),
}

/// The server's side of one test, shared with the imports while a call runs.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) manifest: Option<Manifest>,
    pub(crate) caller: Option<Caller>,
    pub(crate) settings: BTreeMap<String, String>,
    pub(crate) storage: BTreeMap<String, String>,
    pub(crate) books: BTreeMap<String, BookFacts>,
    pub(crate) clock: i64,
    pub(crate) recorded: Vec<Recorded>,
    pub(crate) sent: Vec<Sent>,
    pub(crate) logs: Vec<Logged>,
    pub(crate) sleeps: Vec<u32>,
}

impl State {
    pub(crate) fn manifest(&self) -> &Manifest {
        self.manifest.as_ref().expect("a manifest")
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<RefCell<State>>>> = const { RefCell::new(None) };
}

/// The state of the call running on this thread.
pub(crate) fn current<R>(use_state: impl FnOnce(&mut State) -> R) -> R {
    let state = CURRENT.with(|current| current.borrow().clone()).unwrap_or_else(|| {
        panic!("wordperch_plugin: host imports work only in a component or inside a TestHost call (TestHost::run)")
    });
    let mut state = state.borrow_mut();
    use_state(&mut state)
}

struct Started<P> {
    plugin: P,
    contributions: Result<Contributions, String>,
}

/// The server, for one plugin's tests. See the [module documentation](self).
pub struct TestHost<P> {
    state: Rc<RefCell<State>>,
    instances: RefCell<BTreeMap<String, Rc<Started<P>>>>,
}

impl<P: Plugin + Default> TestHost<P> {
    /// A server with the plugin installed and approved, from its `plugin.json`. Panics if the server would refuse the
    /// manifest. The clock starts at 1,700,000,000 (14 November 2023).
    pub fn new(manifest: &str) -> Self {
        let manifest = Manifest::parse(manifest).unwrap_or_else(|problem| panic!("plugin.json: {problem}"));
        let problems = manifest.problems();
        assert!(
            problems.is_empty(),
            "the server would refuse plugin.json: {}",
            problems.join("; ")
        );
        let state = State {
            manifest: Some(manifest),
            clock: 1_700_000_000,
            ..State::default()
        };
        Self {
            state: Rc::new(RefCell::new(state)),
            instances: RefCell::default(),
        }
    }

    /// The owner's value for a setting.
    pub fn with_setting(self, key: &str, value: &str) -> Self {
        self.state.borrow_mut().settings.insert(key.into(), value.into());
        self
    }

    /// A row already in the plugin's storage.
    pub fn with_storage(self, key: &str, value: &str) -> Self {
        self.state.borrow_mut().storage.insert(key.into(), value.into());
        self
    }

    /// A book in the library.
    pub fn with_book(self, book: BookFacts) -> Self {
        self.state.borrow_mut().books.insert(book.id.clone(), book);
        self
    }

    /// An answer for the plugin's HTTP requests.
    pub fn with_answer(self, answer: Recorded) -> Self {
        self.record(answer);
        self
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

    /// The plugin's storage as it is now: every row, reader rows included.
    pub fn storage(&self) -> BTreeMap<String, String> {
        self.state.borrow().storage.clone()
    }

    pub fn logs(&self) -> Vec<Logged> {
        self.state.borrow().logs.clone()
    }

    /// The HTTP requests the plugin sent, in order, as the server sent them.
    pub fn sent(&self) -> Vec<Sent> {
        self.state.borrow().sent.clone()
    }

    /// The milliseconds of each `testing::sleep`, which returns at once here.
    pub fn sleeps(&self) -> Vec<u32> {
        self.state.borrow().sleeps.clone()
    }

    /// Runs `body` as if it were a call from `caller` (none: a schedule, a lookup or a hook), so code that uses the
    /// imports can be tested on its own.
    pub fn run<R>(&self, caller: Option<&Caller>, body: impl FnOnce() -> R) -> R {
        let previous = CURRENT.with(|current| current.borrow_mut().replace(self.state.clone()));
        let previous_caller = std::mem::replace(&mut self.state.borrow_mut().caller, caller.cloned());
        struct Restore(Option<Rc<RefCell<State>>>, Option<Caller>, Rc<RefCell<State>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                self.2.borrow_mut().caller = self.1.take();
                CURRENT.with(|current| *current.borrow_mut() = self.0.take());
            }
        }
        let _restore = Restore(previous, previous_caller, self.state.clone());
        body()
    }

    /// The instance for `caller`, started on first use as the server starts one.
    fn instance(&self, caller: Option<&Caller>) -> Rc<Started<P>> {
        let key = match caller {
            None => "plugin".to_owned(),
            Some(caller) if caller.is_owner() => "owner".to_owned(),
            Some(caller) => format!("reader {}", caller.reader_id.as_deref().unwrap_or_default()),
        };
        if let Some(started) = self.instances.borrow().get(&key) {
            return started.clone();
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
        self.instances.borrow_mut().insert(key, started.clone());
        started
    }

    /// Calls `body` on the started instance for `caller`. Panics if the plugin couldn't start.
    fn on<R>(&self, caller: Option<&Caller>, body: impl FnOnce(&P, &Contributions) -> R) -> R {
        let started = self.instance(caller);
        let contributions = started
            .contributions
            .as_ref()
            .unwrap_or_else(|e| panic!("Could not start: {e}"));
        self.run(caller, || body(&started.plugin, contributions))
    }

    /// What the plugin's own instance contributes, or why the server would leave it failed ("Could not start: …").
    pub fn start(&self) -> Result<Contributions, String> {
        self.instance(None).contributions.clone()
    }

    /// Drops every instance, as the server does when the plugin is restarted or upgraded. Storage stays.
    pub fn restart(&self) {
        for (_, started) in std::mem::take(&mut *self.instances.borrow_mut()) {
            self.run(None, || started.plugin.stop());
        }
    }
}

/// The server's calls.
impl<P: Plugin + Default> TestHost<P> {
    /// Calls an endpoint as the server routes a request for `path` (an actual path, `?query` allowed, such as
    /// `hello/Ada?loud=true`): it finds the declared endpoint, checks the caller's access and fills in the parameters.
    pub fn call(&self, caller: &Caller, method: Method, path: &str) -> Result<Response, CallError> {
        self.call_with_body(caller, method, path, None)
    }

    /// [`call`](Self::call) with a JSON body.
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

    /// Hands a request to the plugin as is.
    pub fn handle(&self, request: Request) -> Result<Response, String> {
        let caller = request.caller.clone();
        self.on(Some(&caller), |plugin, _| plugin.handle(request))
    }

    /// Renders a view for `request.caller`.
    pub fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let caller = request.caller.clone();
        self.on(Some(&caller), |plugin, _| plugin.render(view, request))
    }

    /// Runs a view's action for `action.request.caller`.
    pub fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        let caller = action.request.caller.clone();
        self.on(Some(&caller), |plugin, _| plugin.act(view, action))
    }

    /// Why the server would drop `node` as a tree of `view`, checked with the view's declared actions.
    pub fn problems(&self, view: &str, node: &ViewNode) -> Vec<String> {
        let actions = self.on(None, |_, contributions| {
            let declared = contributions.views.iter().find(|v| v.id == view);
            declared
                .unwrap_or_else(|| panic!("the plugin declares no view {view}"))
                .actions
                .clone()
        });
        node.problems(&actions.iter().map(String::as_str).collect::<Vec<_>>())
    }

    pub fn deliver(&self, hook: &str, event: ReaderEvent) -> Result<(), HookFailure> {
        self.on(None, |plugin, _| plugin.deliver(hook, event))
    }

    pub fn lookup(&self, source: &str, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        self.on(None, |plugin, _| plugin.lookup(source, query))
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
