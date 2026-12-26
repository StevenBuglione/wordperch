use super::sources::strictest;
use super::{Api, Arc, Asking, Error, Grant, Linked, Reader, Services, Stop, native, query, with_upstream};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_provider_api::AgeLimit;
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::{Connection, now};

use crate::api::access;

const NATIVE: &str = wordperch_folders_api::NATIVE;

fn grant_of(linked: &Linked) -> Grant {
    Grant {
        id: linked.id.clone(),
        name: linked.name.clone(),
        digest: [0; 32],
        fence: linked.fence.clone(),
        renew: false,
        display: false,
        key: false,
        key_libraries: None,
    }
}

const fn reader_of(grant: Grant, linked: Linked, connection: String, asking: Option<Arc<Asking>>) -> Reader {
    Reader {
        grant,
        linked,
        connection,
        device: None,
        scheduled: true,
        key_libraries: None,
        asking,
    }
}

type Listed = (Vec<Reader>, Option<query::Scope>);

fn sources_of<S: Services>(db: &Connection, principal: &str) -> wordperch_store::Result<Listed> {
    let closed = Error::Failure("sign_in_required");
    if !access::person_may::<S>(db, principal, Through::App, Permission::ReadLibrary)? {
        return Err(closed);
    }
    let name = S::AccountsReader::active_name(db, principal)?.unwrap_or_default();
    let (mut readers, mut folders) = (Vec::new(), None);
    for connection in S::AccountsReader::sources_without_a_session(db, principal, now())? {
        let linked = if connection == NATIVE {
            let sections = native::sections::<S>(db, principal)?;
            folders = Some(query::Scope {
                connection: connection.clone(),
                sections: sections.into_iter().map(|section| section.id).collect(),
                age: None,
                listed: None,
            });
            Linked {
                id: principal.to_owned(),
                upstream_id: principal.to_owned(),
                name: name.clone(),
                fence: Vec::new(),
                created: None,
                in_vault: false,
            }
        } else {
            S::AccountsUpstream::scheduled(db, principal, &connection)?
        };
        readers.push(reader_of(grant_of(&linked), linked, connection, None));
    }
    if readers.is_empty() {
        return Err(closed);
    }
    Ok((readers, folders))
}

async fn browsable<S: Services>(api: &Arc<Api<S>>, reader: &Reader, age: Option<AgeLimit>) -> Result<bool, Stop> {
    let (principal, connection) = (reader.grant.id.clone(), reader.connection.clone());
    let found =
        api.db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::browsable(db, &principal, &connection, age)?)));
    Ok(found.await?)
}

pub(in crate::api) async fn library_of<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
) -> Result<(Reader, query::View), Stop> {
    let person = principal.to_owned();
    let (readers, folders) = api
        .db(move |store| store.read(|db| sources_of::<S>(db, &person)))
        .await?;
    let mut sources = Vec::new();
    let mut unreached = None;
    for reader in &readers {
        if reader.connection == NATIVE {
            native::list(api, principal).await?;
            sources.extend(folders.clone());
            continue;
        }
        let reached = with_upstream(api, reader).await;
        match reached {
            Ok(upstream) if !browsable(api, reader, upstream.age).await? => {
                unreached = Some(crate::api::served::unavailable());
            }
            Ok(upstream) => sources.extend(upstream.view().sources),
            Err(stop) => unreached = Some(stop),
        }
    }
    if sources.is_empty() {
        return Err(unreached.unwrap_or_else(crate::api::served::unavailable));
    }
    let age = sources.iter().fold(None, |age, scope| strictest(age, scope.age));
    for scope in &mut sources {
        scope.age = age;
    }
    let reader = readers.into_iter().next().ok_or_else(crate::api::served::unavailable)?;
    Ok((reader, query::View { sources }))
}

pub(in crate::api) async fn scheduled<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<Reader, Stop> {
    opened(api, principal, None).await
}

pub(in crate::api) async fn on_behalf<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    through: Through,
    permission: Permission,
) -> Result<Reader, Stop> {
    let asking = Asking {
        through,
        permission,
        scope: None,
    };
    opened(api, principal, Some(Arc::new(asking))).await
}

pub(in crate::api) async fn for_agent<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<Reader, Stop> {
    on_behalf(api, principal, Through::Agent, Permission::UseAi).await
}

async fn opened<S: Services>(api: &Arc<Api<S>>, principal: &str, asking: Option<Arc<Asking>>) -> Result<Reader, Stop> {
    let p = principal.to_owned();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let connection = S::AccountsReader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                let linked = S::AccountsUpstream::scheduled(db, &p, &connection)?;
                Ok(reader_of(grant_of(&linked), linked, connection, asking))
            })
        })
        .await?)
}
