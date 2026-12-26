use std::collections::HashSet;

use super::{Api, Arc, Reach, Reader, Services, Stop, Upstream, query, with_upstream};
use wordperch_accounts_api::{reader::Reader as _, upstream::Upstream as _};
use wordperch_folders_api::NATIVE;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::loans::Loans as _;
use wordperch_library_api::members::Members as _;
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::{Error, now};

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

fn linked_sources<S: Services>(db: &rusqlite::Connection, original: &Reader) -> wordperch_store::Result<Vec<Reader>> {
    let grant = &original.grant;
    let connections = if original.scheduled {
        S::AccountsUpstream::sources_of(db, &grant.id, now())?
    } else {
        S::AccountsReader::sources(db, grant, now())?
    };
    if original.scheduled && connections.is_empty() {
        return Err(Error::Failure("sign_in_required"));
    }
    connections
        .into_iter()
        .map(|connection| {
            if connection == original.connection {
                return Ok(original.clone());
            }
            let linked = S::AccountsUpstream::scheduled(db, &grant.id, &connection)?;
            Ok(Reader {
                linked,
                connection,
                ..original.clone()
            })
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
    let (mut opened, known) = opened
        .filter(|opened| opened.upstream.source.grant.id == reader.grant.id && opened.upstream.others.is_empty())
        .map(|opened| (opened.upstream, opened.sources))
        .unzip();
    let sources = match known.filter(|sources: &Vec<Reader>| !sources.is_empty()) {
        Some(sources) => sources,
        None => available(api, reader).await?,
    };
    if sources.len() == 1 && sources.first().is_some_and(|s| s.connection == reader.connection) {
        return match opened.filter(|opened| opened.source.connection == reader.connection) {
            Some(opened) => Ok(opened),
            None => with_upstream(api, reader).await,
        };
    }
    let mut accessible = Vec::new();
    let mut pending = tokio::task::JoinSet::new();
    for (index, source) in sources.into_iter().enumerate() {
        if let Some(opened) = opened.take_if(|opened| opened.source.connection == source.connection) {
            accessible.push((index, opened));
            continue;
        }
        let state = Arc::clone(api);
        pending.spawn(async move {
            let access = with_upstream(&state, &source).await;
            (index, source.connection, access)
        });
    }
    let mut missed = Vec::new();
    let mut reason = super::super::served::unavailable();
    while let Some(result) = pending.join_next().await {
        let (index, connection, access) = result.map_err(|_| super::super::served::unavailable())?;
        match access {
            Ok(upstream) => accessible.push((index, upstream)),
            Err(stop @ Stop::Library(code)) => {
                missed.extend(Reach::missing(code).map(|reach| (connection, reach)));
                reason = stop;
            }
            Err(stop) => return Err(stop),
        }
    }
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
    connection: &str,
    now: i64,
) -> wordperch_store::Result<HashSet<String>> {
    let mut books = HashSet::new();
    for loan in S::LibraryLoans::borrowed(db, principal, now)? {
        if S::LibraryCatalogQuery::view_borrows(view, db, connection, &loan.book)? {
            books.insert(loan.book);
        }
    }
    Ok(books)
}
