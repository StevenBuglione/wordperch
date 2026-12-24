use std::sync::Arc;
use wordperch_reading_api::feedback::Feedback as _;

use axum::response::Response;
use wordperch_reading_api::feedback;

use super::super::Api;
use super::{Call, Private, Stop, id_in, library, no_content, ok, sent_from_here};
use crate::Services;

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    List,
    Mark(String),
    Reply(String),
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    route: Route,
) -> (Private, Result<Response, Stop>) {
    match route {
        Route::List => (Private::Before, feedback_list(api).await),
        Route::Mark(id) => (Private::After, mark_feedback(api, call, id).await),
        Route::Reply(id) => (Private::After, reply_feedback(api, call, id).await),
    }
}

async fn feedback_list<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    library(api).await?;
    let list = api
        .db(|store| store.read(|db| Ok(S::ReadingFeedback::list(db)?)))
        .await?;
    Ok(ok(&list))
}

async fn mark_feedback<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    id_in(&id, 36..=36, "feedback_not_found")?;
    let change: feedback::Change = call.json(2_048, "invalid_feedback").await?;
    library(api).await?;
    api.db(move |store| store.write(|tx| S::ReadingFeedback::mark(tx, &id, &change.state, wordperch_store::now())))
        .await?;
    Ok(no_content())
}

async fn reply_feedback<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    id_in(&id, 36..=36, "feedback_not_found")?;
    let reply: feedback::Reply = call.json(2_048, "invalid_feedback").await?;
    library(api).await?;
    api.db(move |store| {
        store.write(|tx| S::ReadingFeedback::reply(tx, &id, &reply.body, reply.up_to_chapter, wordperch_store::now()))
    })
    .await?;
    Ok(no_content())
}
