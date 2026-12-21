use super::{Api, Arc, Error, Library, Services, Stop, permissions, utf16};
use wordperch_accounts_api::local::Local as _;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::{Linked, Upstream as _};
use wordperch_folders_api::Folders as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::source::SourceCalls as _;
use wordperch_store::now;

pub(super) async fn available<S: Services>(api: &Arc<Api<S>>, id: &str) -> Result<Option<Vec<Library>>, Stop> {
    let reader = id.to_owned();
    let native = api
        .db(move |store| {
            store.read(|db| -> wordperch_store::Result<_> {
                if !S::AccountsLocal::enrolled(db, &reader)? {
                    return Ok(Vec::new());
                }
                S::Folders::sections(db)
            })
        })
        .await?;
    let mut available = kavita_libraries(api, id, None).await?;
    let principal = id.to_owned();
    let memberships = api
        .db(move |store| store.read(|db| S::AccountsUpstream::members(db, &principal)))
        .await?;
    for link in memberships.into_iter().filter(|m| m.state == "linked") {
        let source = format!("member-{}", link.id);
        if let Some(libraries) = kavita_libraries(api, id, Some(source)).await? {
            available
                .get_or_insert_with(Vec::new)
                .extend(libraries.into_iter().map(|mut l| {
                    l.name = format!("{} · {}", link.name, l.name);
                    l
                }));
        }
    }
    if !native.is_empty() {
        available
            .get_or_insert_with(Vec::new)
            .extend(native.into_iter().map(|s| Library {
                id: permissions::provider_id(&s.id),
                name: s.name,
            }));
    }
    Ok(available)
}
async fn kavita_libraries<S: Services>(
    api: &Arc<Api<S>>,
    id: &str,
    source: Option<String>,
) -> Result<Option<Vec<Library>>, Stop> {
    if source.is_none() && !api.serves_library().await {
        return Ok(None);
    }
    let Some(aead) = api.aead() else { return Ok(None) };
    let p = id.to_owned();
    let found = api
        .db(move |store| {
            store.read(
                |db| -> wordperch_store::Result<Option<(String, Linked, Option<String>)>> {
                    let Some(connection) = source.or(S::AccountsReader::active_connection(db)?) else {
                        return Ok(None);
                    };
                    let linked = match S::AccountsUpstream::scheduled(db, &p, &connection) {
                        Ok(linked) => linked,
                        Err(Error::Failure(_)) => return Ok(None),
                        Err(e) => return Err(e),
                    };
                    let base = if connection.starts_with("member-") {
                        S::LibrarySource::base_url(db, &connection)?
                    } else {
                        S::AccountsOwnerReaders::active_source(db)?.map(|(_, base)| base)
                    };
                    Ok(Some((connection, linked, base)))
                },
            )
        })
        .await?;
    let Some((connection, linked, base)) = found else {
        return Ok(None);
    };
    let Some(kavita) = crate::api::catalog::connection(api, &connection, base).await else {
        return Ok(None);
    };
    let scope = connection.clone();
    let upstream_id = linked.upstream_id.clone();
    let key = api
        .db(move |store| Ok(S::AccountsUpstream::key(store, &aead, &linked, &connection, now())))
        .await?;
    let Ok(key) = key else { return Ok(None) };
    match kavita.linked(&key).await {
        Ok(account) if account.id == upstream_id => {}
        _ => return Ok(None),
    }
    let Ok(sections) = kavita.libraries(&key).await else {
        return Ok(None);
    };
    let upstream_id =
        |id: &str| !id.is_empty() && utf16::utf16_len(id) <= 256 && !id.chars().any(utf16::is_iso_control);
    if !sections.iter().all(|s| upstream_id(&s.id)) {
        return Ok(None);
    }
    let mut libraries: Vec<(String, Library)> = sections
        .into_iter()
        .map(|s| {
            let id = permissions::provider_id(&wordperch_library_api::catalog::query::section(&scope, &s.id));
            (s.name.to_lowercase(), Library { id, name: s.name })
        })
        .collect();
    libraries.sort_by(|a, b| utf16::compare(&a.0, &b.0));
    Ok(Some(libraries.into_iter().map(|(_, l)| l).collect()))
}
