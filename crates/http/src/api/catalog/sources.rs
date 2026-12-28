use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use tokio::sync::mpsc;

use super::reached::Way;
use super::{Api, Arc, KEY_REJECTED, Reach, Reader, Services, Stop, Upstream, query, with_upstream};
use crate::api::prepare::require_current;
use wordperch_accounts_api::{reader::Reader as _, upstream::Upstream as _};
use wordperch_folders_api::NATIVE;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::loans::Loans as _;
use wordperch_library_api::members::Members as _;
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::{Error, now};

const UNAVAILABLE: &str = "upstream_unavailable";

impl<K> Upstream<K> {
    pub(in crate::api) fn view(&self) -> query::View {
        let by_key = self.source.key_libraries.is_some();
        if !self.others.is_empty() {
            return query::View {
                sources: self.others.clone(),
                by_key,
            };
        }
        let source = &self.source.connection;
        let ids = self
            .libraries
            .iter()
            .filter_map(|(id, _)| {
                if source == "native-folders" && id.starts_with("member-") {
                    return Some(id.clone());
                }
                let (c, raw) = query::resolve(source, id)?;
                (c == *source && query::section(source, raw) == *id).then(|| raw.to_owned())
            })
            .collect();
        let current = query::Scope {
            connection: source.clone(),
            sections: ids,
            age: self.age,
            listed: self
                .age
                .filter(|_| source != "native-folders")
                .map(|limit| query::Listed {
                    reader: self.source.grant.id.clone(),
                    limit,
                }),
        };
        query::View {
            sources: vec![current],
            by_key,
        }
    }
}

pub(in crate::api) async fn available<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<Vec<Reader>, Stop> {
    let original = reader.clone();
    let mut sources = api
        .db(move |store| store.read(|db| linked_sources::<S>(db, &original)))
        .await?;
    if let Some(chosen) = &reader.key_libraries {
        sources.retain(|source| chosen.iter().any(|library| may_hold(&source.connection, library)));
        if sources.is_empty() {
            sources.push(reader.clone());
        }
    }
    Ok(sources)
}

fn may_hold(connection: &str, library: &str) -> bool {
    if connection == NATIVE {
        return library.starts_with("member-");
    }
    query::resolve(connection, library).is_some_and(|(owner, _)| owner == connection)
}

pub(in crate::api) fn linked_sources<S: Services>(
    db: &rusqlite::Connection,
    original: &Reader,
) -> wordperch_store::Result<Vec<Reader>> {
    let grant = &original.grant;
    let mut connections = if original.scheduled {
        S::AccountsUpstream::sources_of(db, &grant.id, now())?
    } else {
        S::AccountsReader::sources(db, grant, now())?
    };
    if original.scheduled && connections.is_empty() {
        connections.push(S::AccountsUpstream::first_source_of(db, &grant.id, now())?);
    }
    connections
        .into_iter()
        .filter_map(|connection| {
            if connection == original.connection {
                return Some(Ok(original.clone()));
            }
            match S::AccountsUpstream::scheduled(db, &grant.id, &connection) {
                Ok(linked) => Some(Ok(Reader {
                    linked,
                    connection,
                    ..original.clone()
                })),
                Err(Error::Failure(_)) => None,
                Err(why) => Some(Err(why)),
            }
        })
        .collect()
}

fn limit_of_the_missed<S: Services>(
    db: &rusqlite::Connection,
    principal: &str,
    missed: &[String],
) -> wordperch_store::Result<Option<AgeLimit>> {
    let mut limit = None;
    for connection in missed {
        let known = S::LibraryCatalogSync::state(db, principal, connection)?;
        limit = strictest(limit, known.and_then(|state| state.limit));
    }
    Ok(limit)
}

fn strictest(a: Option<AgeLimit>, b: Option<AgeLimit>) -> Option<AgeLimit> {
    match (a, b) {
        (Some(a), Some(b)) => Some(AgeLimit {
            rating: a.rating.min(b.rating),
            include_unrated: a.include_unrated && b.include_unrated,
        }),
        (a, b) => a.or(b),
    }
}

pub(in crate::api) struct Opening<K> {
    pub(in crate::api) upstream: Upstream<K>,
    pub(in crate::api) sources: Vec<Reader>,
}

struct Waits {
    connection: String,
    asked: Instant,
    until: Instant,
    once_more: bool,
    leaves: bool,
}

fn way<S: Services>(api: &Api<S>, source: &Reader, now: Instant) -> Way {
    if source.connection == NATIVE {
        return Way::Ask(Duration::ZERO);
    }
    let way = api.reached.way(&source.connection, now);
    if source.scheduled && way == Way::StillAsking {
        return Way::Ask(Duration::ZERO);
    }
    way
}

fn ask<S: Services>(
    api: &Arc<Api<S>>,
    source: Reader,
) -> impl Future<Output = Result<Upstream<S::KavitaClient>, Stop>> + Send + use<S> {
    let api = Arc::clone(api);
    async move {
        let access = with_upstream(&api, &source).await;
        api.reached.settled(&source.connection);
        access
    }
}

async fn alone<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<Upstream<S::KavitaClient>, Stop> {
    match way(api, reader, Instant::now()) {
        Way::Ask(_) | Way::StillAsking => with_upstream(api, reader).await,
        Way::Silent => Err(Stop::Library(UNAVAILABLE)),
        Way::AskOnceMore(patience) => {
            match tokio::time::timeout(patience, tokio::spawn(ask(api, reader.clone()))).await {
                Ok(answer) => answer.map_err(|_| super::super::served::unavailable())?,
                Err(_) => Err(Stop::Library(UNAVAILABLE)),
            }
        }
    }
}

pub(super) async fn no_longer_linked<S: Services>(api: &Arc<Api<S>>, reader: &Reader, otherwise: &'static str) -> Stop {
    let reader = reader.clone();
    match api
        .db(move |store| store.read(|db| require_current::<S>(db, &reader)))
        .await
    {
        Ok(()) => Stop::Fail(Error::Failure(otherwise)),
        Err(Error::Failure(KEY_REJECTED)) => Stop::Library(KEY_REJECTED),
        Err(why) => why.into(),
    }
}

struct Gathering<K> {
    accessible: Vec<(usize, Upstream<K>)>,
    missed: Vec<(String, Reach)>,
    pending: HashMap<usize, Waits>,
    reason: Stop,
}

impl<K> Gathering<K> {
    fn waits_for(&mut self, index: usize, connection: &str, way: Way, (now, leaves): (Instant, bool)) -> bool {
        let (patience, once_more) = match way {
            Way::Silent => return self.leaves_out(connection, Reach::Silent),
            Way::StillAsking => return self.leaves_out(connection, Reach::Asked),
            Way::Ask(patience) => (patience, false),
            Way::AskOnceMore(patience) => (patience, true),
        };
        let waits = Waits {
            connection: connection.to_owned(),
            asked: now,
            until: now + patience,
            once_more,
            leaves: leaves || once_more,
        };
        self.pending.insert(index, waits);
        true
    }

    fn leaves_out(&mut self, connection: &str, reach: Reach) -> bool {
        self.missed.push((connection.to_owned(), reach));
        self.reason = Stop::Library(UNAVAILABLE);
        false
    }

    fn until(&self) -> Option<Instant> {
        self.pending
            .values()
            .filter(|waits| waits.once_more || (waits.leaves && !self.accessible.is_empty()))
            .map(|waits| waits.until)
            .min()
    }

    fn heard(&mut self, index: usize, access: Result<Upstream<K>, Stop>) -> Result<(), Stop> {
        let Some(waits) = self.pending.remove(&index) else {
            return Ok(());
        };
        match access {
            Ok(upstream) => self.accessible.push((index, upstream)),
            Err(stop @ Stop::Library(code)) => {
                self.missed
                    .extend(Reach::missing(code).map(|reach| (waits.connection, reach)));
                self.reason = stop;
            }
            Err(stop) => return Err(stop),
        }
        Ok(())
    }

    async fn leave_the_late<S: Services>(&mut self, api: &Arc<Api<S>>, principal: &str) -> Result<(), Stop> {
        let now = Instant::now();
        let others_answered = !self.accessible.is_empty();
        let late: Vec<usize> = self
            .pending
            .iter()
            .filter(|(_, waits)| (waits.once_more || (waits.leaves && others_answered)) && waits.until <= now)
            .map(|(index, _)| *index)
            .collect();
        for index in late {
            let Some(mut waits) = self.pending.remove(&index) else {
                continue;
            };
            if !waits.once_more && !limit_is_known(api, principal, &waits.connection).await? {
                waits.leaves = false;
                self.pending.insert(index, waits);
                continue;
            }
            api.reached.late(&waits.connection, waits.asked);
            let reach = if waits.once_more { Reach::Silent } else { Reach::Asked };
            self.missed.push((waits.connection, reach));
        }
        Ok(())
    }
}

async fn gather<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    sources: Vec<Reader>,
    mut opened: Option<Upstream<S::KavitaClient>>,
) -> Result<Gathering<S::KavitaClient>, Stop> {
    let mut gathering = Gathering {
        accessible: Vec::new(),
        missed: Vec::new(),
        pending: HashMap::new(),
        reason: super::super::served::unavailable(),
    };
    let (told, mut answers) = mpsc::unbounded_channel();
    for (index, source) in sources.into_iter().enumerate() {
        if let Some(opened) = opened.take_if(|opened| opened.source.connection == source.connection) {
            gathering.accessible.push((index, opened));
            continue;
        }
        let now = Instant::now();
        let leaves = source.connection != NATIVE && !source.scheduled;
        if gathering.waits_for(index, &source.connection, way(api, &source, now), (now, leaves)) {
            let answer = ask(api, source);
            let told = told.clone();
            tokio::spawn(async move { told.send((index, answer.await)) });
        }
    }
    drop(told);
    while !gathering.pending.is_empty() {
        let answer = match gathering.until() {
            Some(until) => tokio::time::timeout_at(until.into(), answers.recv()).await,
            None => Ok(answers.recv().await),
        };
        match answer {
            Ok(answer) => {
                let (index, access) = answer.ok_or_else(super::super::served::unavailable)?;
                gathering.heard(index, access)?;
            }
            Err(_) => gathering.leave_the_late(api, principal).await?,
        }
    }
    Ok(gathering)
}

async fn limit_is_known<S: Services>(api: &Arc<Api<S>>, principal: &str, connection: &str) -> Result<bool, Stop> {
    let (p, c) = (principal.to_owned(), connection.to_owned());
    Ok(api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::state(db, &p, &c)?.is_some())))
        .await?)
}

pub(in crate::api) async fn combined<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
) -> Result<Upstream<S::KavitaClient>, Stop> {
    combined_with(api, reader, None).await
}

pub(in crate::api) async fn combined_with<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    opened: Option<Opening<S::KavitaClient>>,
) -> Result<Upstream<S::KavitaClient>, Stop> {
    let (opened, known) = opened
        .filter(|opened| opened.upstream.source.grant.id == reader.grant.id && opened.upstream.others.is_empty())
        .map(|opened| (opened.upstream, opened.sources))
        .unzip();
    let sources = match known.filter(|sources: &Vec<Reader>| !sources.is_empty()) {
        Some(sources) => sources,
        None => available(api, reader).await?,
    };
    if sources.is_empty() {
        return Err(no_longer_linked(api, reader, "no_library").await);
    }
    if sources.len() == 1 && sources.first().is_some_and(|s| s.connection == reader.connection) {
        return match opened.filter(|opened| opened.source.connection == reader.connection) {
            Some(opened) => Ok(opened),
            None => alone(api, reader).await,
        };
    }
    let Gathering {
        mut accessible,
        missed,
        reason,
        ..
    } = gather(api, &reader.grant.id, sources, opened).await?;
    accessible.sort_by_key(|(index, _)| *index);
    let mut usable = accessible.into_iter().map(|(_, access)| access);
    let mut first = usable.next().ok_or(reason)?;
    first.others = first.view().sources;
    first.missed = missed;
    for access in usable {
        first.others.extend(access.view().sources);
        first.can_download |= access.can_download && !access.libraries.is_empty();
        first.age = strictest(first.age, access.age);
        first.libraries.extend(access.libraries);
    }
    let principal = reader.grant.id.clone();
    let away: Vec<String> = first.missed.iter().map(|(connection, _)| connection.clone()).collect();
    let (priorities, remembered) = api
        .db(move |store| {
            store.read(|db| {
                let limit = limit_of_the_missed::<S>(db, &principal, &away)?;
                Ok((S::LibraryMembers::names(db)?, limit))
            })
        })
        .await?;
    first.age = strictest(first.age, remembered);
    for scope in &mut first.others {
        scope.age = first.age;
    }
    first.libraries.sort_by_key(|(id, _)| {
        let owner = query::resolve(&first.source.connection, id);
        let known = owner.as_ref().map(|(c, _)| c);
        priorities
            .iter()
            .position(|(c, _)| c == id || Some(c) == known)
            .unwrap_or(usize::MAX)
    });
    Ok(first)
}

pub(in crate::api) fn borrowed_books<S: Services>(
    db: &rusqlite::Connection,
    principal: &str,
    view: &query::View,
    now: i64,
) -> wordperch_store::Result<HashSet<String>> {
    let mut books = HashSet::new();
    for loan in S::LibraryLoans::borrowed(db, principal, now)? {
        if S::LibraryCatalogQuery::view_borrows(view, db, &loan.lender, &loan.book)? {
            books.insert(loan.book);
        }
    }
    Ok(books)
}
