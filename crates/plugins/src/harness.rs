use std::time::{Duration, Instant};

use wasmtime::component::{InstancePre, Linker};
use wasmtime::{Engine, ResourceLimiter, Store, StoreLimits, StoreLimitsBuilder, Trap, UpdateDeadline};

pub use self::world::exports::wordperch::plugin::harness::{
    AccountState, AnswerAudio, AnswerPiece, Conversation, Failure, HeardPiece, Image, Input, Model, Operation,
    OperationKind, Outcome, Output, Piece, Problem, ProposedAction, Support, Task, Tool, ToolCall, ToolResult,
    ToolRoute, Tools, Usage,
};
use self::world::{HarnessPlugin, HarnessPluginPre};

mod world {
    wasmtime::component::bindgen!({
        world: "harness-plugin",
        path: "../../plugins/wit",
        exports: { default: async },
    });
}

pub const MOST_LINE: usize = 1 << 20;
pub const MOST_OUTPUT: usize = 4 << 20;
const UNINTERRUPTED_TICKS: u64 = 2;
const REST: Duration = Duration::from_millis(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub memory: usize,
    pub fuel: u64,
    pub message: Duration,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            memory: 16 << 20,
            fuel: 1_000_000_000,
            message: Duration::from_secs(2),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("not a harness translator: {0}")]
pub struct Refusal(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("The harness plugin stopped working")]
    Stopped,
    #[error("The harness plugin took too long")]
    TooSlow,
    #[error("The harness plugin or its program sent too much at once")]
    TooMuch,
    #[error("The session has ended")]
    Ended,
}

struct State {
    limits: StoreLimits,
    memory: usize,
    deadline: Instant,
}

impl ResourceLimiter for State {
    fn memory_growing(&mut self, current: usize, desired: usize, maximum: Option<usize>) -> wasmtime::Result<bool> {
        let allowed = self.limits.memory_growing(current, desired, maximum)?;
        if allowed {
            self.memory = desired;
        }
        Ok(allowed)
    }

    fn table_growing(&mut self, current: usize, desired: usize, maximum: Option<usize>) -> wasmtime::Result<bool> {
        self.limits.table_growing(current, desired, maximum)
    }

    fn instances(&self) -> usize {
        self.limits.instances()
    }

    fn tables(&self) -> usize {
        self.limits.tables()
    }

    fn memories(&self) -> usize {
        self.limits.memories()
    }
}

struct Live {
    store: Store<State>,
    plugin: HarnessPlugin,
}

pub struct Translator {
    engine: Engine,
    pre: HarnessPluginPre<State>,
    bounds: Bounds,
}

impl std::fmt::Debug for Translator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Translator")
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl Translator {
    pub fn new(bytes: &[u8], bounds: Bounds) -> Result<Self, Refusal> {
        let refused = |error: wasmtime::Error| Refusal(error.to_string());
        let engine = crate::engine::engine().map_err(refused)?;
        let component = crate::engine::compile(&engine, bytes).map_err(refused)?;
        let imports: Vec<String> = component
            .component_type()
            .imports(&engine)
            .map(|(name, _)| name.to_owned())
            .collect();
        if !imports.is_empty() {
            return Err(Refusal(format!("it imports {}", imports.join(", "))));
        }
        let pre: InstancePre<State> = Linker::new(&engine).instantiate_pre(&component).map_err(refused)?;
        let pre = HarnessPluginPre::new(pre).map_err(refused)?;
        crate::engine::tick(&engine, "harness-epoch");
        Ok(Self { engine, pre, bounds })
    }

    pub async fn describe(&self) -> Result<Support, Fault> {
        let mut live = self.instance().await?;
        let answer = live
            .plugin
            .wordperch_plugin_harness()
            .call_describe(&mut live.store)
            .await;
        answer.map_err(|error| fault(&error))
    }

    pub async fn open(&self, operation: &Operation) -> Result<(Session, Vec<Output>), Fault> {
        let mut live = self.instance().await?;
        let outputs = live
            .plugin
            .wordperch_plugin_harness()
            .call_open(&mut live.store, operation)
            .await
            .map_err(|error| fault(&error))?;
        let mut session = Session {
            live: Some(live),
            bounds: self.bounds,
            newest: 0,
            stopped: 0,
            muted: false,
        };
        let outputs = session.accept(outputs)?;
        Ok((session, outputs))
    }

    async fn instance(&self) -> Result<Live, Fault> {
        let state = State {
            limits: StoreLimitsBuilder::new()
                .memory_size(self.bounds.memory)
                .memories(1)
                .tables(16)
                .table_elements(10_000)
                .instances(32)
                .build(),
            memory: 0,
            deadline: Instant::now(),
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|state| state);
        store.epoch_deadline_callback(|context| {
            Ok(if Instant::now() >= context.data().deadline {
                UpdateDeadline::Interrupt
            } else {
                UpdateDeadline::YieldCustom(1, Box::pin(tokio::time::sleep(REST)))
            })
        });
        arm(&mut store, self.bounds)?;
        let plugin = self
            .pre
            .instantiate_async(&mut store)
            .await
            .map_err(|error| fault(&error))?;
        Ok(Live { store, plugin })
    }
}

pub struct Session {
    live: Option<Live>,
    bounds: Bounds,
    newest: u32,
    stopped: u32,
    muted: bool,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("live", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl Session {
    pub async fn handle(&mut self, input: &Input) -> Result<Vec<Output>, Fault> {
        let Some(mut live) = self.live.take() else {
            return Err(Fault::Ended);
        };
        match input {
            Input::Line(text) if text.len() > MOST_LINE => return Err(Fault::TooMuch),
            Input::Interrupt => {
                self.stopped = self.newest;
                self.muted = true;
            }
            Input::Audio(_) | Input::Text(_) => self.muted = false,
            Input::Line(_) | Input::Exited(_) | Input::ToolResult(_) | Input::Stop => {}
        }
        arm(&mut live.store, self.bounds)?;
        let outputs = live
            .plugin
            .wordperch_plugin_harness()
            .call_handle(&mut live.store, input)
            .await
            .map_err(|error| fault(&error))?;
        self.live = Some(live);
        self.accept(outputs)
    }

    pub const fn is_open(&self) -> bool {
        self.live.is_some()
    }

    pub fn memory(&self) -> usize {
        self.live.as_ref().map_or(0, |live| live.store.data().memory)
    }

    pub fn fuel_used(&self) -> u64 {
        let left = self.live.as_ref().and_then(|live| live.store.get_fuel().ok());
        left.map_or(0, |left| self.bounds.fuel.saturating_sub(left))
    }

    fn accept(&mut self, mut outputs: Vec<Output>) -> Result<Vec<Output>, Fault> {
        if outputs.iter().map(size).sum::<usize>() > MOST_OUTPUT {
            self.live = None;
            return Err(Fault::TooMuch);
        }
        if let Some(end) = outputs.iter().position(|output| matches!(output, Output::Ended(_))) {
            outputs.truncate(end + 1);
            self.live = None;
        }
        outputs.retain(|output| self.wanted(output));
        Ok(outputs)
    }

    fn wanted(&mut self, output: &Output) -> bool {
        let (Output::Answer(AnswerPiece { answer, .. }) | Output::Audio(AnswerAudio { answer, .. })) = output else {
            return true;
        };
        self.newest = self.newest.max(*answer);
        if self.muted {
            self.stopped = self.newest;
        }
        !self.muted && *answer > self.stopped
    }
}

fn size(output: &Output) -> usize {
    size_of::<Output>()
        + match output {
            Output::Write(text) | Output::Reference(text) | Output::Ended(Outcome::Finished(text)) => text.len(),
            Output::Started(model) => model.as_ref().map_or(0, String::len),
            Output::Answer(piece) => piece.text.len(),
            Output::Reasoning(piece) => piece.text.len(),
            Output::Heard(piece) => piece.text.len(),
            Output::Audio(audio) => audio.pcm.len(),
            Output::Proposed(proposal) => proposal.action.len(),
            Output::ToolCall(call) => call.id.len() + call.name.len() + call.arguments.len(),
            Output::Usage(usage) => usage.model.as_ref().map_or(0, String::len),
            Output::Models(models) => models.iter().map(model_size).sum(),
            Output::Ended(Outcome::Failed(failure)) => failure.detail.as_ref().map_or(0, String::len),
            Output::CloseInput | Output::Account(_) => 0,
        }
}

fn model_size(model: &Model) -> usize {
    size_of::<Model>() + model.id.len() + model.label.len() + model.about.as_ref().map_or(0, String::len)
}

fn arm(store: &mut Store<State>, bounds: Bounds) -> Result<(), Fault> {
    store.data_mut().deadline = Instant::now() + bounds.message;
    store.set_epoch_deadline(UNINTERRUPTED_TICKS);
    store.set_fuel(bounds.fuel).map_err(|_| Fault::Stopped)
}

fn fault(error: &wasmtime::Error) -> Fault {
    match error.downcast_ref::<Trap>() {
        Some(Trap::Interrupt | Trap::OutOfFuel) => Fault::TooSlow,
        _ => Fault::Stopped,
    }
}
