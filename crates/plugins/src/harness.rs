use std::time::{Duration, Instant};

use wasmtime::component::{Component, InstancePre, Linker};
use wasmtime::{Engine, ResourceLimiter, Store, StoreLimits, StoreLimitsBuilder, Trap, UpdateDeadline};

use wordperch_harness_api::{
    Allowance, Fault, Harness, Input, Model, Opened, Operation, Outcome, Output, Pending, Support, WorkState,
};

use self::told::HarnessPlan;
use self::world::{HarnessPlugin, HarnessPluginPre};

mod convert;
mod shipped;

pub(crate) use shipped::loaded;
pub use shipped::{Installed, Shelved};

mod world {
    wasmtime::component::bindgen!({
        world: "harness-plugin",
        path: "../../plugins/wit",
        exports: { default: async },
    });
}

mod told {
    wasmtime::component::bindgen!({
        world: "harness-plan",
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
    plan: Option<HarnessPlan>,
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
    pub fn of(engine: Engine, component: &Component, bounds: Bounds) -> Result<Self, Refusal> {
        let refused = |error: wasmtime::Error| Refusal(error.to_string());
        let imports: Vec<String> = component
            .component_type()
            .imports(&engine)
            .map(|(name, _)| name.to_owned())
            .collect();
        if !imports.is_empty() {
            return Err(Refusal(format!("it imports {}", imports.join(", "))));
        }
        let pre: InstancePre<State> = Linker::new(&engine).instantiate_pre(component).map_err(refused)?;
        let pre = HarnessPluginPre::new(pre).map_err(refused)?;
        Ok(Self { engine, pre, bounds })
    }

    async fn describe(&self) -> Result<Support, Fault> {
        let mut live = self.instance().await?;
        let guest = live.plugin.wordperch_plugin_harness();
        let answer = guest.call_describe(&mut live.store).await;
        answer.map(convert::support).map_err(|error| fault(&error))
    }

    pub async fn begin(&self, operation: Operation) -> Result<(Session, Vec<Output>), Fault> {
        let talks = matches!(operation, Operation::Conversation(_));
        let mut live = self.instance().await?;
        let guest = live.plugin.wordperch_plugin_harness();
        let outputs = guest
            .call_open(&mut live.store, &convert::operation(operation))
            .await
            .map_err(|error| fault(&error))?;
        let mut session = Session {
            live: Some(live),
            bounds: self.bounds,
            newest: 0,
            stopped: 0,
            muted: false,
            working: talks.then(Working::default),
            allowance: None,
        };
        let outputs = session.accept(outputs.into_iter().map(convert::output).collect())?;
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
        let instance = self.pre.instance_pre().instantiate_async(&mut store).await;
        let instance = instance.map_err(|error| fault(&error))?;
        let plugin = HarnessPlugin::new(&mut store, &instance).map_err(|error| fault(&error))?;
        let plan = HarnessPlan::new(&mut store, &instance).ok();
        Ok(Live { store, plugin, plan })
    }
}

#[derive(Debug, Default)]
struct Working(Vec<String>);

impl Working {
    fn told(&mut self, id: &str, state: WorkState) {
        self.0.retain(|known| known != id);
        if state == WorkState::Started {
            self.0.push(id.to_owned());
        }
    }
}

pub struct Session {
    live: Option<Live>,
    bounds: Bounds,
    newest: u32,
    stopped: u32,
    muted: bool,
    working: Option<Working>,
    allowance: Option<Allowance>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("live", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl Session {
    pub async fn feed(&mut self, input: Input) -> Result<Vec<Output>, Fault> {
        let Some(mut live) = self.live.take() else {
            return Err(Fault::Ended);
        };
        match &input {
            Input::Line(text) if text.len() > MOST_LINE => return Err(Fault::TooMuch),
            Input::Interrupt => {
                self.stopped = self.newest;
                self.muted = true;
                self.working = self.working.take().map(|_| Working::default());
            }
            Input::Audio(_) | Input::Text(_) => self.muted = false,
            Input::Line(_) | Input::Noticed(_) | Input::Returned { .. } | Input::Exited(_) | Input::Stop => {}
        }
        arm(&mut live.store, self.bounds)?;
        let guest = live.plugin.wordperch_plugin_harness();
        let outputs = guest
            .call_handle(&mut live.store, &convert::input(input))
            .await
            .map_err(|error| fault(&error))?;
        if outputs.iter().any(convert::ends) {
            self.allowance = said(&mut live).await;
        }
        self.live = Some(live);
        self.accept(outputs.into_iter().map(convert::output).collect())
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
        if let Some(working) = &mut self.working {
            if let Output::Reasoning { .. } = output {
                return !self.muted && !working.0.is_empty();
            }
            if let Output::Work { id, state } = output
                && !self.muted
            {
                working.told(id, *state);
            }
        }
        let (Output::Answer { answer, .. } | Output::Audio { answer, .. } | Output::Called { answer, .. }) = output
        else {
            return true;
        };
        self.newest = self.newest.max(*answer);
        if self.muted {
            self.stopped = self.newest;
        }
        !self.muted && *answer > self.stopped
    }
}

impl Harness for Translator {
    fn support(&self) -> Pending<'_, Support> {
        Box::pin(self.describe())
    }

    fn open(&self, operation: Operation) -> Pending<'_, Opened> {
        Box::pin(async move {
            let (session, outputs) = self.begin(operation).await?;
            let session: Box<dyn wordperch_harness_api::Session> = Box::new(session);
            Ok((session, outputs))
        })
    }
}

impl wordperch_harness_api::Session for Session {
    fn handle(&mut self, input: Input) -> Pending<'_, Vec<Output>> {
        Box::pin(self.feed(input))
    }

    fn is_open(&self) -> bool {
        self.live.is_some()
    }

    fn allowance(&self) -> Option<Allowance> {
        self.allowance
    }
}

async fn said(live: &mut Live) -> Option<Allowance> {
    let plan = live.plan.as_ref()?.wordperch_plugin_plan();
    let told = plan.call_reported(&mut live.store).await.ok()??;
    Some(Allowance {
        used: told.used.min(100),
        resets_at: told.resets_at,
    })
}

fn size(output: &Output) -> usize {
    size_of::<Output>()
        + match output {
            Output::Started(model) => model.as_ref().map_or(0, String::len),
            Output::Write(text)
            | Output::Reference(text)
            | Output::UsedTool(text)
            | Output::Ended(Outcome::Finished(text))
            | Output::Answer { text, .. }
            | Output::Reasoning { text, .. }
            | Output::Heard { text, .. } => text.len(),
            Output::Audio { pcm, .. } => pcm.len(),
            Output::Proposed { action, .. } => action.len(),
            Output::Called {
                call, name, arguments, ..
            } => call.len() + name.len() + arguments.len(),
            Output::Work { id, .. } => id.len(),
            Output::Usage(usage) => usage.model.as_ref().map_or(0, String::len),
            Output::Models(models) => models.iter().map(model_size).sum(),
            Output::Ended(Outcome::Failed(failure)) => failure.detail.as_ref().map_or(0, String::len),
            Output::CloseInput | Output::Account(_) | Output::Question(_) => 0,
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
