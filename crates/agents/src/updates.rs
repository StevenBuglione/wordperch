use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::Error;
use crate::images::{ImageUpdate, LayoutFn, ProgramImages, ProgramSource, RecipeImages, SmokeFn};
use crate::progress::Installs;
use crate::recipes::ImageRecipe;
use crate::recipes::document::Document;
use crate::supervisor::{BoxFuture, Clock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helper {
    pub label: &'static str,
    pub sha256: String,
}

pub type HelperFn = Arc<dyn Fn() -> Option<Helper> + Send + Sync>;

pub fn no_helper() -> HelperFn {
    Arc::new(|| None)
}

#[derive(Clone)]
pub struct HarnessPlan {
    pub recipe: ImageRecipe,
    pub source: ProgramSource,
    pub layout: LayoutFn,
    pub smoke: SmokeFn,
    pub helper: HelperFn,
    pub unmanaged: bool,
}

impl std::fmt::Debug for HarnessPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HarnessPlan({})", self.recipe.program)
    }
}

impl HarnessPlan {
    pub fn unavailable(document: &Document, platform: &str) -> Option<Self> {
        let recipe = document
            .downloads
            .keys()
            .find_map(|offered| document.harness(offered)?.image_recipe().ok())?;
        Some(Self::waiting(recipe, &document.missing(platform)))
    }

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
            helper: no_helper(),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRecord {
    pub at: SystemTime,
    pub outcome: Outcome,
    pub image: Option<String>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repair {
    Unneeded,
    Repaired,
    NotAllowed,
    Cancelled,
    Failed(UpdateRecord),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Owner,
    Queued,
    Idle,
    Tick,
}

pub type BusyFn = Arc<dyn Fn(String) -> BoxFuture<bool> + Send + Sync>;
pub type RefreshFn = Arc<dyn Fn(String) -> BoxFuture<()> + Send + Sync>;
pub type PlansFn = Arc<dyn Fn() -> Vec<HarnessPlan> + Send + Sync>;

pub struct ImageUpdates {
    images: Arc<RecipeImages>,
    plans: PlansFn,
    busy: BusyFn,
    clock: Clock,
    refresh: RefreshFn,
    only_when_allowed: bool,
    pub interval: Duration,
    pub retry: Duration,
    records: Mutex<BTreeMap<String, UpdateRecord>>,
    due: Mutex<BTreeMap<String, SystemTime>>,
    asked: Mutex<BTreeSet<String>>,
    installs: Arc<Installs>,
    turn: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for ImageUpdates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImageUpdates")
    }
}

async fn tick_every(me: std::sync::Weak<ImageUpdates>, delay: Duration, every: Duration) {
    if let Some(updates) = me.upgrade() {
        updates.mend().await;
    }
    tokio::time::sleep(delay).await;
    loop {
        let Some(updates) = me.upgrade() else { return };
        updates.tick().await;
        drop(updates);
        tokio::time::sleep(every).await;
    }
}

impl ImageUpdates {
    pub fn new(images: Arc<RecipeImages>, plans: PlansFn, busy: BusyFn, clock: Clock) -> Self {
        Self {
            images,
            plans,
            busy,
            clock,
            refresh: Arc::new(|_| Box::pin(async {})),
            only_when_allowed: false,
            interval: Duration::from_hours(24),
            retry: Duration::from_mins(15),
            records: Mutex::new(BTreeMap::new()),
            due: Mutex::new(BTreeMap::new()),
            asked: Mutex::default(),
            installs: Arc::default(),
            turn: tokio::sync::Mutex::new(()),
        }
    }

    #[must_use]
    pub fn refreshing(mut self, refresh: RefreshFn) -> Self {
        self.refresh = refresh;
        self
    }

    #[must_use]
    pub const fn only_when_allowed(mut self) -> Self {
        self.only_when_allowed = true;
        self
    }

    pub fn installs(&self) -> &Arc<Installs> {
        &self.installs
    }

    pub fn installable(&self, program: &str) -> bool {
        self.plan(program)
            .is_some_and(|plan| !matches!(plan.source, ProgramSource::Refused(_)))
    }

    fn plan(&self, program: &str) -> Option<HarnessPlan> {
        (self.plans)().into_iter().find(|p| p.recipe.program == program)
    }

    pub fn last(&self) -> BTreeMap<String, UpdateRecord> {
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub async fn mend(&self) {
        let _turn = self.turn.lock().await;
        for plan in (self.plans)() {
            let repair = self.put_right(&plan).await;
            if repair == Repair::Unneeded && self.has_an_old_helper(&plan).await {
                drop(self.check(&plan, (self.clock)(), Ask::Tick).await);
            }
        }
    }

    async fn has_an_old_helper(&self, plan: &HarnessPlan) -> bool {
        if matches!(plan.source, ProgramSource::Refused(_)) {
            return false;
        }
        match (plan.helper)() {
            Some(helper) => self.images.has_another_helper(&plan.recipe, &helper).await,
            None => false,
        }
    }

    pub async fn repair(&self, program: &str) -> Repair {
        let _turn = self.turn.lock().await;
        match self.plan(program) {
            Some(plan) => self.put_right(&plan).await,
            None => Repair::NotAllowed,
        }
    }

    async fn put_right(&self, plan: &HarnessPlan) -> Repair {
        let (program, revision) = (plan.recipe.program.as_str(), plan.recipe.revision.as_str());
        let untrusted = self.images.untrusted(program);
        if !untrusted && !self.images.lost(program).await {
            return Repair::Unneeded;
        }
        if untrusted && self.images.reinstate(program, revision).await.unwrap_or(false) {
            tracing::info!(program, "a program returned to the image its plugin was approved with");
            return Repair::Repaired;
        }
        if matches!(plan.source, ProgramSource::Refused(_)) {
            return Repair::NotAllowed;
        }
        let why = if untrusted {
            "built from a recipe this server no longer trusts"
        } else {
            "gone"
        };
        tracing::warn!(program, why, "a program's image can't be used and is being rebuilt");
        match self.check(plan, (self.clock)(), Ask::Owner).await {
            None => Repair::Cancelled,
            Some(record) if record.outcome == Outcome::Failed => Repair::Failed(record),
            Some(_) => Repair::Repaired,
        }
    }

    pub async fn update_idle(&self, program: &str) -> Option<Outcome> {
        let _turn = self.turn.lock().await;
        if self.images.current(program).await.is_none() && !self.images.untrusted(program) {
            return None;
        }
        let installable = |plan: &HarnessPlan| !matches!(plan.source, ProgramSource::Refused(_));
        let plan = self.plan(program).filter(installable)?;
        let record = self.check(&plan, (self.clock)(), Ask::Idle).await;
        record.map(|record| record.outcome)
    }

    fn unask(&self, program: &str) {
        self.asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(program);
    }

    pub fn cancel(&self, program: &str) {
        self.unask(program);
        self.installs.cancel(program);
    }

    pub async fn forget(&self, program: &str) -> Result<(), Error> {
        self.cancel(program);
        let _turn = self.turn.lock().await;
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(program);
        self.due
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(program);
        self.images.forget(program).await
    }

    fn asked(&self, program: &str, ask: Ask, busy: bool) -> bool {
        let mut asked = self.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let wanted = matches!(ask, Ask::Owner | Ask::Queued) || asked.contains(program);
        if wanted && busy {
            asked.insert(program.to_owned());
        } else {
            asked.remove(program);
        }
        wanted
    }

    pub async fn tick(&self) -> BTreeMap<String, UpdateRecord> {
        let _turn = self.turn.lock().await;
        let now = (self.clock)();
        let mut done = BTreeMap::new();
        for program in self.programs() {
            let due = self
                .due
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&program)
                .copied();
            if due.is_some_and(|d| d > now) {
                continue;
            }
            (self.refresh)(program.clone()).await;
            if let Some(plan) = self.plan(&program) {
                let record = self.check(&plan, now, Ask::Tick).await;
                done.extend(record.map(|record| (program, record)));
            }
        }
        done
    }

    pub async fn check_now(&self, program: &str) -> Result<UpdateRecord, Error> {
        let _turn = self.turn.lock().await;
        if self.programs().iter().any(|p| p == program) {
            (self.refresh)(program.to_owned()).await;
        }
        let plan = self
            .plan(program)
            .ok_or_else(|| Error::refused(format!("No recipe for {program}")))?;
        self.check(&plan, (self.clock)(), Ask::Owner)
            .await
            .ok_or_else(|| Error::refused(format!("The install of {program} was cancelled")))
    }

    pub async fn check_queued(&self, program: &str) {
        let _turn = self.turn.lock().await;
        if !self.installs.queued(program) {
            return;
        }
        (self.refresh)(program.to_owned()).await;
        if !self.installs.queued(program) {
            return;
        }
        match self.plan(program) {
            Some(plan) => drop(self.check(&plan, (self.clock)(), Ask::Queued).await),
            None => self.installs.settle(program),
        }
    }

    async fn check(&self, plan: &HarnessPlan, now: SystemTime, ask: Ask) -> Option<UpdateRecord> {
        let program = plan.recipe.program.clone();
        let untrusted = self.images.untrusted(&program);
        let busy = !untrusted && (self.busy)(program.clone()).await;
        let asked = self.asked(&program, ask, busy);
        let waits = !asked
            && ask == Ask::Tick
            && self.only_when_allowed
            && self.images.current(&program).await.is_some()
            && !self.has_an_old_helper(plan).await;
        let held = !asked && !untrusted && self.images.held(&program).as_ref() == Some(&plan.recipe.revision);
        let install = if ask == Ask::Queued {
            let Some(install) = self.installs.start_queued(&program) else {
                self.unask(&program);
                return None;
            };
            install
        } else {
            self.installs.start(&program)
        };
        let (next, record) = if busy {
            let image = self.images.current(&program).await;
            (
                now + self.retry,
                record(now, Outcome::WaitingForIdle, image, Vec::new()),
            )
        } else if waits || held {
            let image = self.images.current(&program).await;
            (now + self.interval, record(now, Outcome::Unchanged, image, Vec::new()))
        } else {
            let update = self
                .images
                .install(&plan.recipe, &plan.source, &plan.layout, &plan.smoke, &install)
                .await;
            let record = match update {
                ImageUpdate::Updated { image, .. } => record(now, Outcome::Updated, Some(image), Vec::new()),
                ImageUpdate::Unchanged { image } => record(now, Outcome::Unchanged, Some(image), Vec::new()),
                ImageUpdate::Failed { reasons, kept } => record(now, Outcome::Failed, kept, reasons),
                ImageUpdate::Cancelled => return None,
            };
            let wait = if self.images.untrusted(&program) {
                self.retry
            } else {
                self.interval
            };
            (now + wait, record)
        };
        self.due
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(program.clone(), next);
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(program, record.clone());
        Some(record)
    }

    pub async fn rollback(&self, program: &str) -> Result<String, Error> {
        let _turn = self.turn.lock().await;
        self.images.rollback(program).await
    }

    pub async fn images(&self) -> BTreeMap<String, ProgramImages> {
        let mut all = BTreeMap::new();
        for plan in (self.plans)() {
            let described = self.images.describe(&plan.recipe.program).await;
            all.insert(plan.recipe.program, described);
        }
        all
    }

    pub fn programs(&self) -> Vec<String> {
        (self.plans)().into_iter().map(|p| p.recipe.program).collect()
    }

    pub fn start(self: &Arc<Self>, delay: Duration, every: Duration) -> tokio::task::JoinHandle<()> {
        tokio::spawn(tick_every(Arc::downgrade(self), delay, every))
    }
}

fn record(at: SystemTime, outcome: Outcome, image: Option<String>, reasons: Vec<String>) -> UpdateRecord {
    UpdateRecord {
        at,
        outcome,
        image,
        reasons: reasons
            .into_iter()
            .map(|reason| wordperch_signals::clean::text(&reason).into_owned())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::{Outcome, record};

    #[test]
    fn why_a_check_failed_is_kept_without_a_secret() {
        let reasons = vec![
            "Claude did not start: Bearer made-up-token-value was refused".to_owned(),
            "ChatGPT reported another version".to_owned(),
        ];
        let kept = record(SystemTime::UNIX_EPOCH, Outcome::Failed, None, reasons);
        assert_eq!(
            kept.reasons,
            [
                "Claude did not start: Bearer [removed] was refused",
                "ChatGPT reported another version",
            ]
        );
    }
}
