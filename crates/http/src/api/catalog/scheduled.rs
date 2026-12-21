use super::{Api, Arc, Error, Grant, Reader, Services, Stop};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
pub(in crate::api) async fn scheduled<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<Reader, Stop> {
    let p = principal.to_owned();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let connection = S::AccountsReader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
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
                })
            })
        })
        .await?)
}
