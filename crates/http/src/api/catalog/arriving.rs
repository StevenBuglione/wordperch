use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use serde_json::{Value, json};
use wordperch_folders_api::NATIVE;
use wordperch_library_api::catalog::sync::{Arriving, Sync as _, SyncState};
use wordperch_library_api::members::Members as _;
use wordperch_library_api::offline::{DOWN, PLUGIN_OFF};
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
    pub(in crate::api) from: Vec<String>,
    pub(in crate::api) syncing: Option<Value>,
    pub(in crate::api) silent_for_a_while: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Reach {
    Answered,
    Asked,
    Silent,
    PluginOff,
}

impl Reach {
    pub(super) fn missing(code: &str) -> Option<Self> {
        match code {
            PLUGIN_OFF => Some(Self::PluginOff),
            _ => DOWN.contains(&code).then_some(Self::Silent),
        }
    }
}

struct Awaited {
    connection: String,
    state: Option<SyncState>,
    resting: bool,
    reach: Reach,
    silent_for_a_while: bool,
}

impl Awaited {
    fn finished(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.finished_at.is_some())
    }

    fn arriving(&self) -> Arriving {
        match self.reach {
            Reach::Answered => {}
            Reach::Asked => return Arriving::Loading,
            Reach::Silent => return Arriving::Slow,
            Reach::PluginOff => return Arriving::Failed,
        }
        let failure = self.state.as_ref().and_then(|s| s.failure.as_deref());
        match failure {
            _ if self.resting => Arriving::Slow,
            None | Some(PAUSED) => Arriving::Loading,
            Some(code) if DOWN.contains(&code) => Arriving::Slow,
            Some(_) => Arriving::Failed,
        }
    }
}

fn first_sync(sources: &[Awaited], several: bool) -> FirstSync {
    let unfinished = || sources.iter().filter(|source| !source.finished());
    let (done, total) = unfinished()
        .filter_map(|source| source.state.as_ref())
        .filter(|state| state.running())
        .fold((0, 0), |(done, total), state| {
            (done + state.series_done, total + state.series_total)
        });
    let missing = || {
        sources
            .iter()
            .filter(|source| source.reach != Reach::Answered || !source.finished())
    };
    let arriving = missing().map(Awaited::arriving).min();
    FirstSync {
        arriving,
        from: missing()
            .filter(|source| several && Some(source.arriving()) == arriving)
            .map(|source| source.connection.clone())
            .collect(),
        syncing: (total > 0).then(|| json!({"done": done, "total": total})),
        silent_for_a_while: arriving == Some(Arriving::Slow)
            && missing()
                .filter(|source| source.arriving() == Arriving::Slow)
                .all(|source| source.silent_for_a_while),
    }
}

async fn read<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    mut connections: Vec<(String, Reach)>,
) -> Result<FirstSync, Stop> {
    let several = connections.len() > 1;
    connections.retain(|(connection, _)| connection != NATIVE);
    if connections.is_empty() {
        return Ok(FirstSync::default());
    }
    let (state, p) = (Arc::clone(api), principal.to_owned());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let sources = connections
                    .into_iter()
                    .map(|(connection, reach)| {
                        Ok(Awaited {
                            state: S::LibraryCatalogSync::state(db, &p, &connection)?,
                            resting: state.silent.of(&connection).is_some(),
                            reach,
                            silent_for_a_while: state.reached.silent_for_a_while(&connection, Instant::now()),
                            connection,
                        })
                    })
                    .collect::<wordperch_store::Result<Vec<_>>>()?;
                let first = first_sync(&sources, several);
                if first.from.is_empty() {
                    return Ok(first);
                }
                let from = S::LibraryMembers::names(db)?
                    .into_iter()
                    .filter(|(connection, _)| first.from.contains(connection))
                    .map(|(_, name)| name)
                    .collect();
                Ok(FirstSync { from, ..first })
            })
        })
        .await?)
}

pub(in crate::api) async fn arriving<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
) -> Result<FirstSync, Stop> {
    let reached = upstream
        .view()
        .sources
        .into_iter()
        .filter(|scope| !scope.sections.is_empty())
        .map(|scope| (scope.connection, Reach::Answered));
    let connections = reached.chain(upstream.missed.iter().cloned()).collect();
    read(api, &upstream.source.grant.id, connections).await
}

pub(in crate::api) async fn out_of_reach<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    code: &str,
) -> Result<FirstSync, Stop> {
    let Some(reach) = Reach::missing(code).filter(|reach| *reach == Reach::Silent) else {
        return Ok(FirstSync::default());
    };
    let connections = available(api, reader)
        .await?
        .into_iter()
        .map(|source| (source.connection, reach))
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
            connection: "north".to_owned(),
            state,
            resting: false,
            reach: Reach::Answered,
            silent_for_a_while: false,
        }
    }

    fn alone(source: Awaited) -> FirstSync {
        first_sync(&[source], false)
    }

    #[test]
    fn only_a_first_sync_under_way_shows() {
        let shown = |state| alone(source(state)).syncing;
        assert_eq!(shown(Some(state(None, 8, None))), Some(json!({"done": 3, "total": 8})));
        assert_eq!(shown(Some(state(None, 0, None))), None);
        assert_eq!(shown(Some(state(Some(5), 8, None))), None);
        assert_eq!(shown(None), None);
    }

    #[test]
    fn a_library_that_never_finished_says_how_it_stands() {
        let shown = |state| alone(source(state)).arriving;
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
        assert_eq!(first_sync(&[], false).arriving, None);
    }

    #[test]
    fn a_library_still_loading_speaks_for_a_slow_one() {
        let slow = Awaited {
            resting: true,
            ..source(None)
        };
        let finished = source(Some(state(Some(5), 8, None)));
        assert_eq!(first_sync(&[slow, finished], true).arriving, Some(Arriving::Slow));
        let slow = source(Some(state(None, 4, Some("upstream_unavailable"))));
        let both = first_sync(&[slow, source(Some(state(None, 8, None)))], true);
        assert_eq!(both.arriving, Some(Arriving::Loading));
        assert_eq!(both.syncing, Some(json!({"done": 3, "total": 8})));
    }

    #[test]
    fn a_library_left_out_of_the_page_is_slow_even_after_it_synced() {
        let finished = || source(Some(state(Some(5), 8, None)));
        let left_out = Awaited {
            reach: Reach::Silent,
            ..finished()
        };
        let shown = first_sync(&[left_out, finished()], true);
        assert_eq!((shown.arriving, shown.syncing), (Some(Arriving::Slow), None));
        let resting = Awaited {
            resting: true,
            ..finished()
        };
        assert_eq!(alone(resting).arriving, None);
    }

    #[test]
    fn the_libraries_it_is_about_are_named_only_beside_others() {
        let called = |connection: &str, reach| Awaited {
            connection: connection.to_owned(),
            reach,
            ..source(Some(state(Some(5), 8, None)))
        };
        let silent = |connection| called(connection, Reach::Silent);
        let answered = || called("south", Reach::Answered);
        assert_eq!(first_sync(&[silent("north"), answered()], true).from, ["north"]);
        assert_eq!(first_sync(&[silent("north")], true).from, ["north"]);
        assert_eq!(alone(silent("north")).from, Vec::<String>::new());
        assert_eq!(first_sync(&[answered(), answered()], true).from, Vec::<String>::new());
        let both = [silent("north"), silent("west"), answered()];
        assert_eq!(first_sync(&both, true).from, ["north", "west"]);
    }

    #[test]
    fn a_library_still_being_asked_is_loading_and_a_silent_one_says_so_after_a_while() {
        let left_out = |reach, silent_for_a_while| Awaited {
            reach,
            silent_for_a_while,
            ..source(Some(state(Some(5), 8, None)))
        };
        assert_eq!(alone(left_out(Reach::Asked, false)).arriving, Some(Arriving::Loading));
        assert!(!alone(left_out(Reach::Silent, false)).silent_for_a_while);
        assert!(alone(left_out(Reach::Silent, true)).silent_for_a_while);
        let both = [left_out(Reach::Silent, true), left_out(Reach::Silent, false)];
        assert!(!first_sync(&both, true).silent_for_a_while);
        assert!(!alone(left_out(Reach::Answered, true)).silent_for_a_while);
    }

    #[test]
    fn a_library_whose_plugin_is_off_did_not_load_and_is_not_called_slow() {
        let off = Awaited {
            reach: Reach::PluginOff,
            ..source(None)
        };
        assert_eq!(alone(off).arriving, Some(Arriving::Failed));
        assert_eq!(Reach::missing(PLUGIN_OFF), Some(Reach::PluginOff));
        assert_eq!(Reach::missing("upstream_unavailable"), Some(Reach::Silent));
        assert_eq!(Reach::missing("upstream_key_rejected"), None);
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
