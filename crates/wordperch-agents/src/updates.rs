//! The owner's update schedule (Kotlin `ImageUpdates.kt`, #154): once a day, and only while the program is idle.
//! Each check builds the recipe's image if it changed, verifies it and runs its smoke test through
//! [`RecipeImages`]; a failed check keeps the working image and is recorded for the owner. While a program has a
//! container running its check waits and is retried every 15 minutes, so an update never replaces an image under a
//! reader's request.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::Error;
use crate::images::{ImageUpdate, LayoutFn, ProgramImages, ProgramSource, RecipeImages, SmokeFn};
use crate::recipes::ImageRecipe;
use crate::supervisor::{BoxFuture, Clock};

/// One agent program the server keeps an image for: its recipe, where its bytes come from, the files around it and
/// the smoke test a new image must pass. `unmanaged` marks a program the owner installed themselves.
#[derive(Clone)]
pub struct HarnessPlan {
    pub recipe: ImageRecipe,
    pub source: ProgramSource,
    pub layout: LayoutFn,
    pub smoke: SmokeFn,
    pub unmanaged: bool,
}

impl std::fmt::Debug for HarnessPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HarnessPlan({})", self.recipe.program)
    }
}

impl HarnessPlan {
    /// A plan whose program is not available here: every step refuses with `reason` (Kotlin's waiting plans).
    pub fn waiting(recipe: ImageRecipe, reason: &str) -> Self {
        let (layout, smoke) = (reason.to_owned(), reason.to_owned());
        Self {
            recipe,
            source: ProgramSource::Refused(reason.to_owned()),
            layout: Arc::new(move |_| Err(layout.clone())),
            smoke: Arc::new(move |_| {
                let reasons = vec![smoke.clone()];
                Box::pin(async move { reasons })
            }),
            unmanaged: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Updated,
    Unchanged,
    Failed,
    WaitingForIdle,
}

/// The last check of one program: when, what it did, and why it failed when it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRecord {
    pub at: SystemTime,
    pub outcome: Outcome,
    pub image: Option<String>,
    pub reasons: Vec<String>,
}

/// Whether a program has a container running.
pub type BusyFn = Arc<dyn Fn(String) -> BoxFuture<bool> + Send + Sync>;
pub type PlansFn = Arc<dyn Fn() -> Vec<HarnessPlan> + Send + Sync>;

pub struct ImageUpdates {
    images: Arc<RecipeImages>,
    plans: PlansFn,
    busy: BusyFn,
    clock: Clock,
    pub interval: Duration,
    pub retry: Duration,
    records: Mutex<BTreeMap<String, UpdateRecord>>,
    due: Mutex<BTreeMap<String, SystemTime>>,
    /// One check, rollback or tick at a time, as Kotlin's `@Synchronized`.
    turn: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for ImageUpdates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImageUpdates")
    }
}

impl ImageUpdates {
    pub fn new(images: Arc<RecipeImages>, plans: PlansFn, busy: BusyFn, clock: Clock) -> Self {
        Self {
            images,
            plans,
            busy,
            clock,
            interval: Duration::from_hours(24),
            retry: Duration::from_mins(15),
            records: Mutex::new(BTreeMap::new()),
            due: Mutex::new(BTreeMap::new()),
            turn: tokio::sync::Mutex::new(()),
        }
    }

    /// The last check of each program.
    pub fn last(&self) -> BTreeMap<String, UpdateRecord> {
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Checks every program that is due and idle, and returns what it did this time.
    pub async fn tick(&self) -> BTreeMap<String, UpdateRecord> {
        let _turn = self.turn.lock().await;
        let now = (self.clock)();
        let mut done = BTreeMap::new();
        for plan in (self.plans)() {
            let program = plan.recipe.program.clone();
            let due = self
                .due
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&program)
                .copied();
            if due.is_some_and(|d| d > now) {
                continue;
            }
            done.insert(program, self.check(&plan, now).await);
        }
        done
    }

    /// The owner's manual update for one program; it still waits for idle.
    pub async fn check_now(&self, program: &str) -> Result<UpdateRecord, Error> {
        let _turn = self.turn.lock().await;
        let plan = (self.plans)()
            .into_iter()
            .find(|p| p.recipe.program == program)
            .ok_or_else(|| Error::refused(format!("No recipe for {program}")))?;
        Ok(self.check(&plan, (self.clock)()).await)
    }

    async fn check(&self, plan: &HarnessPlan, now: SystemTime) -> UpdateRecord {
        let program = plan.recipe.program.clone();
        let busy = (self.busy)(program.clone()).await;
        let (next, record) = if busy {
            let image = self.images.current(&program).await;
            (
                now + self.retry,
                record(now, Outcome::WaitingForIdle, image, Vec::new()),
            )
        } else {
            let update = self
                .images
                .update(&plan.recipe, &plan.source, &plan.layout, &plan.smoke)
                .await;
            let record = match update {
                ImageUpdate::Updated { image, .. } => record(now, Outcome::Updated, Some(image), Vec::new()),
                ImageUpdate::Unchanged { image } => record(now, Outcome::Unchanged, Some(image), Vec::new()),
                ImageUpdate::Failed { reasons, kept } => record(now, Outcome::Failed, kept, reasons),
            };
            (now + self.interval, record)
        };
        self.due
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(program.clone(), next);
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(program, record.clone());
        record
    }

    /// The owner's rollback (#177), never at the same time as an update. Returns the image now in use.
    pub async fn rollback(&self, program: &str) -> Result<String, Error> {
        let _turn = self.turn.lock().await;
        self.images.rollback(program).await
    }

    /// Each program's current and previous image, for the owner.
    pub async fn images(&self) -> BTreeMap<String, ProgramImages> {
        let mut all = BTreeMap::new();
        for plan in (self.plans)() {
            let described = self.images.describe(&plan.recipe.program).await;
            all.insert(plan.recipe.program, described);
        }
        all
    }

    /// The recipe ids this schedule knows.
    pub fn programs(&self) -> Vec<String> {
        (self.plans)().into_iter().map(|p| p.recipe.program).collect()
    }

    /// The schedule: a first check after `delay`, then every `every` for what is due.
    pub fn start(self: &Arc<Self>, delay: Duration, every: Duration) -> tokio::task::JoinHandle<()> {
        let me = Arc::downgrade(self);
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            loop {
                let Some(updates) = me.upgrade() else { return };
                updates.tick().await;
                drop(updates);
                tokio::time::sleep(every).await;
            }
        })
    }
}

fn record(at: SystemTime, outcome: Outcome, image: Option<String>, reasons: Vec<String>) -> UpdateRecord {
    UpdateRecord {
        at,
        outcome,
        image,
        reasons,
    }
}
