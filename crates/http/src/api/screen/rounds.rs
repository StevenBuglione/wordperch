use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tokio::task::{Id, JoinSet};
use tokio::time::Instant;

pub(super) const EVERY: Duration = Duration::from_mins(15);
const SOON: [Duration; 3] = [Duration::from_secs(10), Duration::from_mins(1), Duration::from_mins(5)];
const BETWEEN_LOOKS: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Missed {
    pub(super) wait: Duration,
}

#[derive(Debug)]
struct Turn {
    due: Option<Instant>,
    rests: Instant,
    began: Instant,
    misses: usize,
    look: Option<Id>,
}

impl Turn {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            due: Some(now),
            rests: now,
            began: now,
            misses: 0,
            look: None,
        }
    }

    fn ask(&mut self) {
        let now = Instant::now();
        self.due = Some(self.due.map_or(now, |due| due.min(now)));
    }

    fn at(&self) -> Option<Instant> {
        match self.look {
            Some(_) => None,
            None => self.due.map(|due| due.max(self.rests)),
        }
    }

    fn ready(&self) -> bool {
        self.at().is_some_and(|at| at <= Instant::now())
    }

    fn begin(&mut self, look: Option<Id>) {
        self.due = None;
        self.began = Instant::now();
        self.look = look;
    }

    fn end(&mut self, result: Result<(), Missed>) {
        let now = Instant::now();
        self.look = None;
        self.rests = now + BETWEEN_LOOKS.max(self.began.elapsed());
        let next = match result {
            Ok(()) => {
                self.misses = 0;
                now + EVERY
            }
            Err(missed) => {
                let soon = SOON.get(self.misses).copied().unwrap_or(EVERY);
                self.misses = self.misses.saturating_add(1);
                let next = now + soon.max(missed.wait).min(EVERY);
                self.rests = self.rests.min(next);
                next
            }
        };
        self.due = Some(self.due.unwrap_or(next));
    }
}

#[derive(Debug)]
pub(super) struct Rounds {
    list: Turn,
    turns: BTreeMap<String, Turn>,
    looks: JoinSet<Result<(), Missed>>,
}

impl Rounds {
    pub(super) fn new() -> Self {
        let mut list = Turn::new();
        list.due = None;
        Self {
            list,
            turns: BTreeMap::new(),
            looks: JoinSet::new(),
        }
    }

    pub(super) fn ask(&mut self) {
        self.list.ask();
    }

    pub(super) fn lists(&self) -> bool {
        self.list.ready()
    }

    fn next(&self) -> Option<Instant> {
        let list = self.list.at();
        if self.list.misses > 0 {
            return list;
        }
        self.turns.values().filter_map(Turn::at).chain(list).min()
    }

    pub(super) async fn due(&mut self) {
        loop {
            let next = self.next();
            let time = async {
                match next {
                    Some(next) => tokio::time::sleep_until(next).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = time => return,
                Some(ended) = self.looks.join_next_with_id() => match ended {
                    Ok((look, result)) => self.ended(look, result),
                    Err(stopped) => {
                        tracing::warn!(%stopped, "a look at what a video plugin has broke off");
                        self.ended(stopped.id(), Err(Missed::default()));
                    }
                },
            }
        }
    }

    fn ended(&mut self, look: Id, result: Result<(), Missed>) {
        match self.turns.values_mut().find(|turn| turn.look == Some(look)) {
            Some(turn) => turn.end(result),
            None => self.list.ask(),
        }
    }

    pub(super) fn unlisted(&mut self) {
        self.list.begin(None);
        self.list.end(Err(Missed::default()));
    }

    pub(super) fn go<P, F>(&mut self, all: bool, there: Vec<(String, P)>, look: impl Fn(P) -> F)
    where
        F: Future<Output = Result<(), Missed>> + Send + 'static,
    {
        if all {
            self.list.begin(None);
            self.list.end(Ok(()));
        }
        let ids: BTreeSet<&String> = there.iter().map(|(id, _)| id).collect();
        self.turns.retain(|id, _| ids.contains(id));
        for (id, plugin) in there {
            let turn = self.turns.entry(id).or_insert_with(Turn::new);
            if all {
                turn.ask();
            }
            if turn.ready() {
                turn.begin(Some(self.looks.spawn(look(plugin)).id()));
            }
        }
    }
}
