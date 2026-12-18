//! The Hello Provider contract component passes the AI provider contract as a WebAssembly provider (Kotlin
//! `HelloProviderContractTest` with its `StandInModel`), on the plugin host's engine. The server registers no AI provider
//! from a plugin, as in Kotlin (#191), so the adapter from the test-only `provider-plugin` world to the kit's
//! `Provider` lives here, beside the stand-in model the world imports.
//!
//! Each task runs on a fresh instance, so a task dropped mid-call (the contract's cancellation) takes its instance with
//! it and the next one starts clean.
#![allow(clippy::expect_used, reason = "tests fail by panicking")]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use wasmtime::Store;
use wasmtime::component::{HasSelf, InstancePre, Linker};
use wordperch_testkit::provider::{
    AccountModel, Accounts, BoxFuture, Branding, Citation, Declaration, Destination, Disclosure, Draft, Execution,
    Failure, Modality, ModelDiscovery, ModelInfo, ModelSource, Outcome, Problem, Provider, Steer, Subject,
    TaskCapability, TaskRequest, TaskResult, Usage,
};

mod world {
    wasmtime::component::bindgen!({
        world: "provider-plugin",
        path: "../../plugins/wit",
        imports: { default: async },
        exports: { default: async },
    });
}

use world::ProviderPlugin;
use world::wordperch::plugin::provider_types as wit;

const PASSAGE: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";
const MODEL: &str = "first-sentence-1";
/// The most one task may take before the adapter gives up on it.
const TASK_TIMEOUT: Duration = Duration::from_secs(10);

/// Kotlin's `StandInModel`: the first sentence of the passage, which can also go offline, stall, drop a reply or
/// answer with a quote that isn't in the passage. It counts what reached it.
#[derive(Debug, Default)]
struct StandIn {
    offline: AtomicBool,
    stall: AtomicBool,
    unground: AtomicBool,
    drop: AtomicBool,
    calls: AtomicUsize,
}

impl StandIn {
    fn first_sentence(passage: &str) -> String {
        let text = passage.trim();
        let sentence = text.split_once(". ").map_or(text, |(first, _)| first);
        let sentence = sentence.strip_suffix('.').unwrap_or(sentence).trim();
        serde_json::json!({
            "meaning": format!("In plain words: {sentence}."),
            "evidence": sentence,
            "answer": sentence,
            "because": format!("The passage says so: {sentence}."),
        })
        .to_string()
    }
}

/// What a store holds: the stand-in the instance's `provider-model` import reaches.
struct Host(Arc<StandIn>);

impl wit::Host for Host {}

#[allow(
    clippy::unused_async_trait_impl,
    reason = "the bindings make every import async; only `complete` can stall"
)]
impl world::wordperch::plugin::provider_model::Host for Host {
    async fn name(&mut self) -> String {
        MODEL.into()
    }

    async fn ready(&mut self) -> bool {
        !self.0.offline.load(Ordering::SeqCst)
    }

    async fn complete(&mut self, _instructions: String, passage: String) -> Result<String, String> {
        let model = &self.0;
        if model.offline.load(Ordering::SeqCst) {
            return Err("stand-in offline".into());
        }
        model.calls.fetch_add(1, Ordering::SeqCst);
        if model.stall.swap(false, Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        if model.drop.swap(false, Ordering::SeqCst) {
            return Err("stand-in dropped the reply".into());
        }
        if model.unground.swap(false, Ordering::SeqCst) {
            return Ok(r#"{"meaning":"In plain words.","evidence":"words that are not there"}"#.into());
        }
        Ok(StandIn::first_sentence(&passage))
    }
}

/// The component as the kit's `Provider`.
struct WasmProvider {
    engine: wasmtime::Engine,
    instance: InstancePre<Host>,
    model: Arc<StandIn>,
    declaration: Declaration,
}

impl WasmProvider {
    async fn new(model: Arc<StandIn>) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/samples-rs/hello-provider-contract/hello-provider-contract.wasm");
        let bytes = std::fs::read(path).expect("the sample component");
        let engine = wordperch_plugins::engine::engine().expect("an engine");
        let component = wordperch_plugins::engine::compile(&engine, &bytes).expect("a component");
        let mut linker = Linker::new(&engine);
        ProviderPlugin::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state).expect("linked");
        let instance = linker.instantiate_pre(&component).expect("instantiable");
        let mut provider = Self {
            engine,
            instance,
            model,
            declaration: placeholder(),
        };
        let (mut store, plugin) = provider.fresh().await;
        let declared = plugin
            .wordperch_plugin_provider()
            .call_declaration(&mut store)
            .await
            .expect("a declaration");
        provider.declaration = declaration(declared);
        provider
    }

    /// A new instance under the plugin host's fuel cap. Nothing ticks the epoch: the adapter bounds each task by time.
    async fn fresh(&self) -> (Store<Host>, ProviderPlugin) {
        let mut store = Store::new(&self.engine, Host(Arc::clone(&self.model)));
        store.set_fuel(10_000_000_000).expect("fuel");
        store.set_epoch_deadline(1);
        let instance = self.instance.instantiate_async(&mut store).await.expect("instance");
        let plugin = ProviderPlugin::new(&mut store, &instance).expect("the provider world");
        (store, plugin)
    }

    async fn task(&self, request: TaskRequest) -> Result<Outcome, Failure> {
        let asked = wit::TaskRequest {
            reader: request.reader.clone(),
            task: request.task.clone(),
            passages: request.passages.clone(),
            language: request.language.clone(),
            model: request.model.clone(),
            question: request.question.clone(),
            study: request.study.is_some(),
        };
        let (mut store, plugin) = self.fresh().await;
        let ran = plugin.wordperch_plugin_provider().call_run(&mut store, &asked).await;
        let answered = ran.map_err(|_| Failure::with(Problem::Failed, "the component trapped"))?;
        let result = answered.map_err(|failure| Failure {
            problem: problem(&failure.problem),
            detail: failure.detail,
        })?;
        Ok(Outcome::from(TaskResult {
            draft: draft(result.draft),
            usage: Usage {
                model: result.usage.model,
                input_units: result.usage.input_units,
                output_units: result.usage.output_units,
                ..Usage::default()
            },
        }))
    }
}

impl Provider for WasmProvider {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn accounts(&self) -> Option<&dyn Accounts> {
        None
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<Outcome, Failure>> {
        Box::pin(async move {
            let ran = tokio::time::timeout(TASK_TIMEOUT, self.task(request)).await;
            ran.unwrap_or(Err(Failure::with(Problem::Unavailable, "the task ran out of time")))
        })
    }

    fn models<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Vec<ModelInfo>, Failure>> {
        Box::pin(async move {
            let (mut store, plugin) = self.fresh().await;
            let listed = plugin.wordperch_plugin_provider().call_models(&mut store, reader).await;
            let listed = listed.map_err(|_| Failure::with(Problem::Failed, "the component trapped"))?;
            Ok(listed.into_iter().map(model).collect())
        })
    }
}

/// A wire code as Kotlin's `ProviderProblem.fromWire` reads it; an unknown one is a contract failure.
fn problem(wire: &str) -> Problem {
    use Problem::{
        Account, Cancelled, Credit, Failed, OutcomeUnknown, Quota, SignInCodeFormat, SignInFailed, SignInSetting,
        SignedOut, Unavailable, Unsupported,
    };
    let all = [
        SignedOut,
        Account,
        Cancelled,
        Unavailable,
        Failed,
        SignInFailed,
        SignInCodeFormat,
        SignInSetting,
        Unsupported,
        Credit,
        OutcomeUnknown,
        Quota,
    ];
    all.into_iter().find(|p| p.wire() == wire).unwrap_or(Failed)
}

fn draft(draft: wit::Draft) -> Draft {
    match draft {
        wit::Draft::Explanation((meaning, evidence)) => Draft::Explanation { meaning, evidence },
        wit::Draft::Answer(answer) => Draft::Answer {
            title: answer.title,
            subtitle: answer.subtitle,
            facts: answer.facts,
            because: answer.because,
            citations: answer
                .citations
                .into_iter()
                .map(|c| Citation {
                    passage: i64::from(c.passage),
                    label: c.label,
                })
                .collect(),
            follow_ups: answer.follow_ups,
            form: None,
        },
    }
}

fn model(info: wit::ModelInfo) -> ModelInfo {
    ModelInfo {
        id: info.id,
        label: info.label,
        tasks: info.tasks,
    }
}

fn modalities(list: Vec<wit::Modality>) -> Vec<Modality> {
    list.into_iter()
        .map(|m| match m {
            wit::Modality::Text => Modality::Text,
            wit::Modality::Image => Modality::Image,
            wit::Modality::Voice => Modality::Voice,
        })
        .collect()
}

/// The component's declaration; the world carries no recipe, device sign-in, hosts or actions, which a local
/// in-process provider declares none of.
fn declaration(d: wit::ProviderDeclaration) -> Declaration {
    Declaration {
        id: d.id,
        label: d.label,
        execution: match d.execution {
            wit::Execution::InProcess => Execution::InProcess,
            wit::Execution::Harness => Execution::Harness,
        },
        destination: match d.destination {
            wit::Location::Local => Destination::Local,
            wit::Location::Remote => Destination::Remote,
        },
        recipient: d.recipient,
        payer: d.payer,
        account: match d.account {
            wit::AccountModel::None => AccountModel::None,
            wit::AccountModel::HouseholdKey => AccountModel::HouseholdKey,
            wit::AccountModel::ReaderSignIn => AccountModel::ReaderSignIn,
            wit::AccountModel::ReaderKey => AccountModel::ReaderKey,
        },
        tasks: d
            .tasks
            .into_iter()
            .map(|t| TaskCapability {
                task: t.task,
                input: modalities(t.input),
                output: modalities(t.output),
                live: t.live,
                prose: t.prose,
            })
            .collect(),
        disclosure: Disclosure {
            cost: d.disclosure.cost,
            data_handling: d.disclosure.data_handling,
            licensing: d.disclosure.licensing,
            sign_in: d.disclosure.sign_in,
        },
        branding: d.branding.map(|b| Branding {
            monogram: b.monogram,
            site: b.site,
            via: b.via,
        }),
        models: d.models.map(|m| ModelDiscovery {
            source: match m.source {
                wit::ModelSource::Default => ModelSource::Default,
                wit::ModelSource::Declared => ModelSource::Declared,
                wit::ModelSource::Configured => ModelSource::Configured,
                wit::ModelSource::Account => ModelSource::Account,
            },
            models: m.models.into_iter().map(model).collect(),
        }),
        ..placeholder()
    }
}

fn placeholder() -> Declaration {
    Declaration {
        id: String::new(),
        label: String::new(),
        execution: Execution::InProcess,
        destination: Destination::Local,
        recipient: String::new(),
        payer: String::new(),
        account: AccountModel::None,
        tasks: Vec::new(),
        disclosure: Disclosure {
            cost: String::new(),
            data_handling: String::new(),
            licensing: String::new(),
            sign_in: None,
        },
        recipe: None,
        device_sign_in: None,
        hosts: Vec::new(),
        branding: None,
        models: None,
        actions: Vec::new(),
    }
}

/// The component on its stand-in model, steered as Kotlin's subject steers it.
struct Hello {
    provider: WasmProvider,
    model: Arc<StandIn>,
}

impl Subject for Hello {
    fn provider(&self) -> &dyn Provider {
        &self.provider
    }

    fn passage(&self) -> &str {
        PASSAGE
    }

    fn good_code(&self) -> Option<String> {
        None
    }

    fn refused_code(&self) -> Option<String> {
        None
    }

    fn stall_next_run(&self) {
        self.model.stall.store(true, Ordering::SeqCst);
    }

    fn stalled(&self) -> bool {
        !self.model.stall.load(Ordering::SeqCst)
    }

    fn sent(&self) -> Option<usize> {
        Some(self.model.calls.load(Ordering::SeqCst))
    }

    fn unground_next_answer(&self) -> bool {
        self.model.unground.store(true, Ordering::SeqCst);
        true
    }

    fn limit_upstream(&self) -> bool {
        self.model.offline.store(true, Ordering::SeqCst);
        true
    }

    fn interrupt_next_answer(&self) -> bool {
        self.model.drop.store(true, Ordering::SeqCst);
        true
    }

    fn waived(&self) -> Vec<(Steer, &'static str)> {
        Vec::new()
    }
}

async fn open() -> Arc<dyn Subject> {
    let model = Arc::new(StandIn::default());
    Arc::new(Hello {
        provider: WasmProvider::new(Arc::clone(&model)).await,
        model,
    })
}

wordperch_testkit::provider_contract!(open);

/// What the contract can't see from outside (Kotlin `HelloProviderFailureTest`): an unreachable model is unavailable
/// and repeats no passage.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unreachable_model_is_unavailable_and_repeats_no_passage() {
    let model = Arc::new(StandIn::default());
    model.offline.store(true, Ordering::SeqCst);
    let provider = WasmProvider::new(Arc::clone(&model)).await;
    let failed = provider
        .run(TaskRequest::new("reader-a", "explain", vec![PASSAGE.into()]))
        .await
        .expect_err("refused");
    assert_eq!(failed.problem, Problem::Unavailable);
    assert!(!format!("{failed:?}").contains(PASSAGE));
    assert_eq!(model.calls.load(Ordering::SeqCst), 0, "nothing reached the model");
}
