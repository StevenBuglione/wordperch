use super::{Api, Arc, Asking, Error, Grant, Reader, Services, Stop};
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::now;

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
                let sources = S::AccountsUpstream::sources_of(db, &p, now())?;
                let connection = sources.into_iter().next().ok_or(Error::Failure("sign_in_required"))?;
                let linked = S::AccountsUpstream::scheduled(db, &p, &connection)?;
                let grant = Grant {
                    id: linked.id.clone(),
                    name: linked.name.clone(),
                    digest: [0; 32],
                    fence: linked.fence.clone(),
                    renew: false,
                    display: false,
                    key: false,
                    key_libraries: None,
                };
                Ok(Reader {
                    grant,
                    linked,
                    connection,
                    device: None,
                    scheduled: true,
                    key_libraries: None,
                    asking,
                })
            })
        })
        .await?)
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
