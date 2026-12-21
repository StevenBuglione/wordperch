use super::{
    Api, Arc, Call, Deserialize, Error, Method, Response, Services, StatusCode, Stop, ok, owner, source_owner,
};
use crate::api::support::{error, query};
use serde::Serialize;
use wordperch_folders_api::{Correction, Folders as _, Job, UPLOAD_LIMIT};
use wordperch_library_api::members::Members as _;

#[derive(Debug, Clone)]
pub(in crate::api) enum Action {
    Discover,
    Inbox,
    Upload,
    Accept(String),
    Scan(String),
    List(String),
    Correct(String, String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Action> {
    let path = local.strip_prefix("admin/libraries/")?;
    let parts = path.split('/').collect::<Vec<_>>();
    match (method, parts.as_slice()) {
        (&Method::GET, ["folders"]) => Some(Action::Discover),
        (&Method::GET, ["inbox"]) => Some(Action::Inbox),
        (&Method::POST, ["inbox"]) => Some(Action::Upload),
        (&Method::POST, [id, "file"]) => Some(Action::Accept(crate::api::segment(id)?)),
        (&Method::POST, [id, "scan"]) => Some(Action::Scan(crate::api::segment(id)?)),
        (&Method::GET, [id, "entries"]) => Some(Action::List(crate::api::segment(id)?)),
        (&Method::PUT, [id, "entries", book]) => {
            Some(Action::Correct(crate::api::segment(id)?, crate::api::segment(book)?))
        }
        _ => None,
    }
}

pub(super) async fn add<S: Services>(api: &Arc<Api<S>>, input: super::NewLibrary) -> Result<Response, Stop> {
    let writable = match input.provider.as_str() {
        "managed" => true,
        "folder" => false,
        _ => return Err(Stop::Fail(Error::Failure("invalid_library"))),
    };
    if input.credential.is_some() || input.reader_accounts {
        return Err(Stop::Fail(Error::Failure("invalid_library")));
    }
    let root = api.config.state.join("library-files");
    let mut response = super::change_members(api, move |tx, now| {
        let id = S::LibraryMembers::register(tx, &input.name, &input.location, &input.provider, now)?;
        S::Folders::connect(
            tx,
            Job {
                root: &root,
                connection: &id,
            },
            &input.location,
            writable,
        )
    })
    .await?;
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Incoming {
    name: String,
    stamp: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    correction: Option<Correction>,
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, call: &mut Call, action: Action) -> Result<Response, Stop> {
    let root = api.config.state.join("library-files");
    if call.parts.method == Method::GET {
        owner(api, &call.parts).await?;
    } else {
        source_owner(api, &call.parts).await?;
    }
    match action {
        Action::Discover => Ok(ok(&api
            .db(move |store| store.read(|db| S::Folders::folders(db, &root)))
            .await?)),
        Action::Inbox => Ok(ok(&api.db(move |_| S::Folders::inbox(&root)).await?)),
        Action::List(id) => Ok(ok(&api
            .db(move |store| store.read(|db| S::Folders::list(db, &id)))
            .await?)),
        Action::Upload => {
            let name = query(&call.parts.uri, "name").ok_or(Stop::Fail(Error::Failure("invalid_library_path")))?;
            if call.parts.headers.get("content-type").and_then(|v| v.to_str().ok()) != Some("application/octet-stream")
            {
                return Err(Stop::Reply(error(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "expected_binary",
                )));
            }
            let bytes = axum::body::to_bytes(std::mem::take(&mut call.body), UPLOAD_LIMIT)
                .await
                .map_err(|_| Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")))?;
            api.db(move |_| S::Folders::upload(&root, &name, &bytes)).await?;
            Ok(ok(&Done { ok: true }))
        }
        Action::Accept(id) => {
            let entry: Incoming = call.json(2048, "invalid_library").await?;
            api.db(move |store| {
                store.read(|db| {
                    S::Folders::accept(
                        db,
                        Job {
                            root: &root,
                            connection: &id,
                        },
                        &entry.name,
                        &entry.stamp,
                    )
                })
            })
            .await?;
            Ok(ok(&Done { ok: true }))
        }
        Action::Scan(id) => {
            let report = api
                .db(move |store| {
                    S::Folders::scan(
                        store,
                        Job {
                            root: &root,
                            connection: &id,
                        },
                        256,
                        wordperch_store::now(),
                    )
                })
                .await?;
            api.folders.clear();
            api.home.libraries_changed();
            Ok(ok(&report))
        }
        Action::Correct(id, entry) => {
            let edit: Patch = call.json(16384, "invalid_metadata").await?;
            api.db(move |store| {
                store.write(|tx| S::Folders::correct(tx, &id, &entry, edit.correction.as_ref(), wordperch_store::now()))
            })
            .await?;
            api.folders.clear();
            api.home.libraries_changed();
            Ok(ok(&Done { ok: true }))
        }
    }
}
