use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use wordperch_folders_api::NATIVE;
use wordperch_library_api::catalog::sync::{Arriving, Sync as _, SyncState};
use wordperch_library_api::offline::DOWN;
use wordperch_store::now;

use super::{Api, Reader, Services, Stop, Upstream, available};

const WAITS: [i64; 5] = [10, 20, 40, 80, 120];
const PAUSED: &str = "paused";

#[derive(Debug, Clone, Copy, Default)]
struct Silence {
    failures: usize,
    until: i64,
}

#[derive(Debug, Default)]
pub(in crate::api) struct Silent(Mutex<HashMap<String, Silence>>);

impl Silent {
    fn of(&self, connection: &str) -> Option<Silence> {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.get(connection).copied()
    }

    pub(in crate::api) fn failed(&self, connection: &str, now: i64) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let silence = held.entry(connection.to_owned()).or_default();
        if silence.until > now {
            return;
        }
        let wait = WAITS
            .get(silence.failures)
            .or(WAITS.last())
            .copied()
            .unwrap_or_default();
        silence.failures = silence.failures.saturating_add(1);
        silence.until = now + wait;
    }

    pub(in crate::api) fn answered(&self, connection: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(connection);
    }

    pub(super) fn resting(&self, connection: &str, now: i64) -> bool {
        self.of(connection).is_some_and(|silence| silence.until > now)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::api) struct FirstSync {
    pub(in crate::api) arriving: Option<Arriving>,
    pub(in crate::api) syncing: Option<Value>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Answered,
    LeftOut,
    Silent,
}

struct Awaited {
    state: Option<SyncState>,
    silent: bool,
    left_out: bool,
}

impl Awaited {
    fn finished(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.finished_at.is_some())
    }

    fn arriving(&self) -> Arriving {
        if self.left_out {
            return Arriving::Slow;
        }
        let failure = self.state.as_ref().and_then(|s| s.failure.as_deref());
        match failure {
            _ if self.silent => Arriving::Slow,
            None | Some(PAUSED) => Arriving::Loading,
            Some(code) if DOWN.contains(&code) => Arriving::Slow,
            Some(_) => Arriving::Failed,
        }
    }
}

fn first_sync(sources: &[Awaited]) -> FirstSync {
    let unfinished = || sources.iter().filter(|source| !source.finished());
    let (done, total) = unfinished()
        .filter_map(|source| source.state.as_ref())
        .filter(|state| state.running())
        .fold((0, 0), |(done, total), state| {
            (done + state.series_done, total + state.series_total)
        });
    FirstSync {
        arriving: sources
            .iter()
            .filter(|source| source.left_out || !source.finished())
            .map(Awaited::arriving)
            .min(),
        syncing: (total > 0).then(|| json!({"done": done, "total": total})),
    }
}

async fn read<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    connections: Vec<(String, Reach)>,
) -> Result<FirstSync, Stop> {
    if connections.is_empty() {
        return Ok(FirstSync::default());
    }
    let (state, p) = (Arc::clone(api), principal.to_owned());
    let sources = api
        .db(move |store| {
            store.read(|db| {
                connections
                    .into_iter()
                    .map(|(connection, reach)| {
                        Ok(Awaited {
                            state: S::LibraryCatalogSync::state(db, &p, &connection)?,
                            silent: reach == Reach::Silent || state.silent.of(&connection).is_some(),
                            left_out: reach == Reach::LeftOut,
                        })
                    })
                    .collect::<wordperch_store::Result<Vec<_>>>()
            })
        })
        .await?;
    Ok(first_sync(&sources))
}

pub(in crate::api) async fn arriving<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
) -> Result<FirstSync, Stop> {
    let reached = upstream
        .view()
        .sources
        .into_iter()
        .filter(|scope| scope.connection != NATIVE && !scope.sections.is_empty())
        .map(|scope| (scope.connection, Reach::Answered));
    let missed = upstream
        .missed
        .iter()
        .map(|connection| (connection.clone(), Reach::LeftOut));
    let connections = reached.chain(missed).collect();
    read(api, &upstream.source.grant.id, connections).await
}

pub(in crate::api) async fn out_of_reach<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<FirstSync, Stop> {
    let connections = available(api, reader)
        .await?
        .into_iter()
        .filter(|source| source.connection != NATIVE)
        .map(|source| (source.connection, Reach::Silent))
        .collect();
    read(api, &reader.grant.id, connections).await
}

pub(in crate::api) fn unanswered<S: Services>(api: &Api<S>, connection: &str) {
    api.silent.failed(connection, now());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(finished: Option<i64>, total: i64, failure: Option<&str>) -> SyncState {
        SyncState {
            started_at: 10,
            finished_at: finished,
            series_total: total,
            series_done: 3,
            failure: failure.map(str::to_owned),
            limit: None,
        }
    }

    fn source(state: Option<SyncState>) -> Awaited {
        Awaited {
            state,
            silent: false,
            left_out: false,
        }
    }

    #[test]
    fn only_a_first_sync_under_way_shows() {
        let shown = |state| first_sync(&[source(state)]).syncing;
        assert_eq!(shown(Some(state(None, 8, None))), Some(json!({"done": 3, "total": 8})));
        assert_eq!(shown(Some(state(None, 0, None))), None);
        assert_eq!(shown(Some(state(Some(5), 8, None))), None);
        assert_eq!(shown(None), None);
    }

    #[test]
    fn a_library_that_never_finished_says_how_it_stands() {
        let shown = |state| first_sync(&[source(state)]).arriving;
        assert_eq!(shown(None), Some(Arriving::Loading));
        assert_eq!(shown(Some(state(None, 0, None))), Some(Arriving::Loading));
        assert_eq!(shown(Some(state(None, 0, Some("paused")))), Some(Arriving::Loading));
        assert_eq!(
            shown(Some(state(None, 0, Some("upstream_unavailable")))),
            Some(Arriving::Slow)
        );
        assert_eq!(
            shown(Some(state(None, 0, Some("upstream_contract")))),
            Some(Arriving::Failed)
        );
        assert_eq!(shown(Some(state(Some(5), 0, None))), None);
        assert_eq!(shown(Some(state(Some(5), 8, Some("upstream_unavailable")))), None);
        assert_eq!(first_sync(&[]).arriving, None);
    }

    #[test]
    fn a_library_still_loading_speaks_for_a_slow_one() {
        let slow = Awaited {
            silent: true,
            ..source(None)
        };
        let finished = source(Some(state(Some(5), 8, None)));
        assert_eq!(first_sync(&[slow, finished]).arriving, Some(Arriving::Slow));
        let slow = source(Some(state(None, 4, Some("upstream_unavailable"))));
        let both = first_sync(&[slow, source(Some(state(None, 8, None)))]);
        assert_eq!(both.arriving, Some(Arriving::Loading));
        assert_eq!(both.syncing, Some(json!({"done": 3, "total": 8})));
    }

    #[test]
    fn a_library_left_out_of_the_page_is_slow_even_after_it_synced() {
        let finished = || source(Some(state(Some(5), 8, None)));
        let left_out = Awaited {
            left_out: true,
            ..finished()
        };
        let shown = first_sync(&[left_out, finished()]);
        assert_eq!((shown.arriving, shown.syncing), (Some(Arriving::Slow), None));
        let silent = Awaited {
            silent: true,
            ..finished()
        };
        assert_eq!(first_sync(&[silent]).arriving, None);
    }

    #[test]
    fn a_silent_library_is_left_alone_for_longer_each_time() {
        let silent = Silent::default();
        let mut now = 1_000;
        for wait in [10, 20, 40, 80, 120, 120] {
            silent.failed("one", now);
            silent.failed("one", now + 1);
            assert!(silent.resting("one", now + wait - 1), "{wait}");
            assert!(!silent.resting("one", now + wait), "{wait}");
            assert!(!silent.resting("two", now), "{wait}");
            now += wait;
        }
        silent.answered("one");
        silent.failed("one", now);
        assert!(!silent.resting("one", now + 10));
    }
}
