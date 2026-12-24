use axum::http::Method;
use wordperch_store::Error;

use super::*;
use crate::api::access::{Manner, admit};
use crate::api::account::{Stop, token};
use crate::api::catalog::{on_behalf, reader, with_upstream};

const ONE_SAVE: &str = "UPDATE reader_permission SET libraries='[\"1\",\"2\"]',download=0,intelligence=0";

fn said<T>(opened: Result<T, Stop>) -> Result<T, &'static str> {
    opened.map_err(|stop| match stop {
        Stop::Fail(Error::Failure(code)) => code,
        Stop::Fail(_) | Stop::Reply(_) | Stop::Library(_) => "something else",
    })
}

async fn opened_after(world: &World, method: Method, path: &str, change: &str) -> Result<Vec<String>, &'static str> {
    let mut asked = axum::http::Request::builder().method(method).uri(path);
    for (name, value) in SIGNED_IN {
        asked = asked.header(name, value);
    }
    let asked = asked.body(Body::empty()).unwrap();
    let (parts, _) = admit(&world.api, asked, Manner::Request).await.unwrap().into_parts();
    let token = said(token(&world.api, &parts, false).await)?;
    let reader = said(reader(&world.api, token, false).await)?;
    world.db.execute_batch(change).unwrap();
    let upstream = said(with_upstream(&world.api, &reader).await)?;
    Ok(upstream.libraries.into_iter().map(|(id, _)| id).collect())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_during_a_request_never_joins_an_old_permission_to_a_new_library() {
    let export = "/api/v2/editions/e1/publication/export";
    let books = "/api/v2/books";
    for (path, allowed) in [(export, false), (books, true)] {
        let world = standing_world(named("reader"));
        let before = opened_after(&world, Method::GET, path, "").await;
        assert!(before.is_ok_and(|libraries| !libraries.is_empty()), "{path}");
        let after = opened_after(&world, Method::GET, path, ONE_SAVE).await;
        if allowed {
            assert!(after.is_ok(), "{path}");
        } else {
            assert_eq!(after, Err("permission_denied"), "{path}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_during_a_reading_app_or_agent_request_is_seen_when_its_library_opens() {
    for (through, permission) in [
        (Through::ReadingApp, Permission::Download),
        (Through::Agent, Permission::UseAi),
    ] {
        let world = standing_world(named("reader"));
        let reader = said(on_behalf(&world.api, "r1", through, permission).await).unwrap();
        assert!(said(with_upstream(&world.api, &reader).await).is_ok(), "{permission:?}");
        world.db.execute_batch(ONE_SAVE).unwrap();
        let after = said(with_upstream(&world.api, &reader).await).map(|_| ());
        assert_eq!(after, Err("permission_denied"), "{permission:?}");
    }
}
