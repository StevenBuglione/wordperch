//! Plugin views and their actions (Kotlin `GET /api/v2/plugin-views` and `POST /api/v2/plugin-views/{id}/{view}/
//! actions`, #107).
//!
//! A view is drawn for the caller from the plugin's tree, read and checked here (`wordperch_plugins::view`): a tree
//! with problems never reaches a client, so a view is left out (and the reason logged) and an action that answers
//! with one fails with 502 `plugin_failed`. An owner-only view is neither shown to nor run for a reader; an action
//! the view didn't declare is refused (422 `undeclared_view_action`) before the plugin runs. A view in a book's
//! Details or the reader is given that book as the reader sees it, its title only with `library:read`.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use wordperch_accounts::Error;
use wordperch_domain::kotlin::utf16_len;
use wordperch_plugins::bindings::exports::wordperch::plugin::plugin::View;
use wordperch_plugins::bindings::exports::wordperch::plugin::views::{ViewAction, ViewRequest};
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, BookQuery, ViewSlot};
use wordperch_plugins::manifest::LIBRARY_READ;
use wordperch_plugins::view::{ViewNode, ViewOut};
use wordperch_plugins::{CALL_TIMEOUT, CallError, RENDER_TIMEOUT, Running};

use super::{Plugins, Who, caller, source_request, trusted_mutation};
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::{error, private, private_json, query};

/// Kotlin's `viewSlot`.
fn slot(name: Option<&str>) -> Option<ViewSlot> {
    match name? {
        "home" => Some(ViewSlot::Home),
        "book_detail" => Some(ViewSlot::BookDetail),
        "settings" => Some(ViewSlot::Settings),
        "reader" => Some(ViewSlot::Reader),
        _ => None,
    }
}

#[derive(Serialize)]
struct Views {
    views: Vec<ViewOut>,
}

/// `GET /plugin-views?slot&book&href`: the views every plugin that may serve the caller shows in that slot.
pub(super) async fn list(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    let Some(slot) = slot(query(&parts.uri, "slot").as_deref()) else {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_view_slot",
        )));
    };
    let who = caller(api, parts).await?;
    let book_id = query(&parts.uri, "book").map(std::borrow::Cow::into_owned);
    let href = query(&parts.uri, "href")
        .map(std::borrow::Cow::into_owned)
        .filter(|h| slot == ViewSlot::Reader && utf16_len(h) <= 512);
    let book = view_book(api, plugins, slot, &who, book_id.as_deref()).await?;
    let gate = who.gate(plugins).await?;
    let mut views = Vec::new();
    for running in plugins.host.running() {
        if !gate.serves(running.id()) {
            continue;
        }
        for view in &running.contributions().views {
            if view.slot != slot || (view.access == Access::Owner && !matches!(who, Who::Owner)) {
                continue;
            }
            let request = ViewRequest {
                caller: who.plugin().wit(),
                book: readable(&running, book.as_ref()),
                book_id: book_id.clone(),
                href: href.clone(),
            };
            if let Some(shown) = render(&running, &who, view, request).await {
                views.push(shown);
            }
        }
    }
    Ok(private_json(StatusCode::OK, &Views { views }))
}

/// One view drawn, or `None` when the plugin shows nothing, fails, times out or answers with a tree outside the
/// catalogue's limits (the plugin's author reads why in the log; the reader just doesn't see the view).
async fn render(running: &Running, who: &Who, view: &View, request: ViewRequest) -> Option<ViewOut> {
    let id = running.id();
    let tree = match running.render(&who.plugin(), &view.id, request, RENDER_TIMEOUT).await {
        Ok(tree) => tree?,
        Err(CallError::Unavailable | CallError::Timeout) => return None,
        Err(CallError::Failed(why)) => {
            tracing::info!(target: "wordperch_plugins", "plugin {id} view failed: {why}");
            return None;
        }
    };
    let node = match ViewNode::from_json(&tree) {
        Ok(node) => node,
        Err(why) => {
            tracing::info!(target: "wordperch_plugins", "plugin {id} view {} dropped: {why}", view.id);
            return None;
        }
    };
    let problems = node.problems(&view.actions);
    if !problems.is_empty() {
        let first: Vec<&str> = problems.iter().take(3).map(String::as_str).collect();
        tracing::info!(target: "wordperch_plugins", "plugin {id} view {} dropped: {}", view.id, first.join("; "));
        return None;
    }
    Some(ViewOut {
        plugin: id.to_owned(),
        plugin_name: running.name().to_owned(),
        view: view.id.clone(),
        node: node.to_raw(),
    })
}

/// The book, only for a plugin the owner allowed to read the library.
fn readable(running: &Running, book: Option<&BookQuery>) -> Option<BookQuery> {
    book.filter(|_| running.granted().contains(LIBRARY_READ)).cloned()
}

/// Kotlin's `viewBook`: the book a book's Details or the reader asks a view about, titled as the reader (or the
/// reader behind a TV) sees it; `None` for other slots. The owner has no reader's view of a book.
async fn view_book(
    api: &Arc<Api>,
    plugins: &Plugins,
    slot: ViewSlot,
    who: &Who,
    book: Option<&str>,
) -> Result<Option<BookQuery>, Stop> {
    if slot != ViewSlot::BookDetail && slot != ViewSlot::Reader {
        return Ok(None);
    }
    let failure = |code| Stop::Fail(Error::Failure(code));
    let id = book.ok_or_else(|| failure("book_not_found"))?;
    if !api.library_served().await.ok_or(Stop::Forward)? {
        return Err(failure("reader_unavailable"));
    }
    let Who::Reader { reader, .. } = who else {
        return Err(failure("sign_in_required"));
    };
    // A book another reader lent this one opens through the lender's access (`withLoan`).
    let title = crate::api::book::with_book_titled(api, reader, id).await?;
    plugins.books.saw(&reader.grant.id, id);
    Ok(Some(BookQuery {
        title,
        authors: Vec::new(),
        isbn: None,
        language: None,
    }))
}

/// `ViewActionInput`, read as strictly as Kotlin's `Json`; its slot is checked after.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActionInput {
    slot: String,
    action: String,
    #[serde(default)]
    on: Option<bool>,
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    book: Option<String>,
    #[serde(default)]
    href: Option<String>,
}

fn action_name(action: &str) -> bool {
    (1..=40).contains(&action.len())
        && action
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `POST /plugin-views/{id}/{view}/actions`: the plugin answers on the server with the view's new tree, so nothing a
/// plugin wrote runs on the device.
pub(super) async fn act(
    api: &Arc<Api>,
    plugins: &Plugins,
    call: &mut Call,
    id: String,
    view_id: String,
) -> Result<Response, Stop> {
    trusted_mutation(api, &call.parts)?;
    let who = caller(api, &call.parts).await?;
    let input: ActionInput = source_request(call, "invalid_view_action", 16_384).await?;
    let slot = slot(Some(&input.slot)).filter(|_| {
        action_name(&input.action)
            && input.value.as_deref().map_or(0, utf16_len) <= 200
            && input.href.as_deref().map_or(0, utf16_len) <= 512
    });
    let Some(slot) = slot else {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_view_action",
        )));
    };
    let gate = who.gate(plugins).await?;
    let found = plugins
        .host
        .plugin(&id)
        .filter(|_| gate.serves(&id))
        .and_then(|running| {
            let view = running
                .contributions()
                .views
                .iter()
                .find(|view| view.id == view_id && view.slot == slot)
                .cloned()?;
            Some((running, view))
        });
    let Some((running, view)) = found else {
        return Err(Stop::Reply(error(StatusCode::NOT_FOUND, "plugin_view_not_found")));
    };
    let book = view_book(api, plugins, slot, &who, input.book.as_deref()).await?;
    if view.access == Access::Owner && !matches!(who, Who::Owner) {
        return Ok(twice(error(StatusCode::FORBIDDEN, "owner_required")));
    }
    if !view.actions.contains(&input.action) {
        return Ok(twice(error(StatusCode::UNPROCESSABLE_ENTITY, "undeclared_view_action")));
    }
    let action = ViewAction {
        action: input.action,
        request: ViewRequest {
            caller: who.plugin().wit(),
            book: readable(&running, book.as_ref()),
            book_id: input.book,
            href: input.href.filter(|_| slot == ViewSlot::Reader),
        },
        on: input.on,
        value: input.value,
    };
    let answer = running.act(&who.plugin(), &view.id, action, CALL_TIMEOUT).await;
    Ok(acted(&running, &view, answer))
}

/// What an action's answer becomes: the view's tree, 204 when it shows nothing now, or a failure.
fn acted(running: &Running, view: &View, answer: Result<Option<String>, CallError>) -> Response {
    let id = running.id();
    let tree = match answer {
        Ok(None) => {
            let mut reply = StatusCode::NO_CONTENT.into_response();
            private(reply.headers_mut());
            return reply;
        }
        Ok(Some(tree)) => tree,
        Err(CallError::Unavailable) => return error(StatusCode::NOT_FOUND, "plugin_view_not_found"),
        Err(CallError::Timeout) => return twice(error(StatusCode::GATEWAY_TIMEOUT, "plugin_timeout")),
        Err(CallError::Failed(why)) => {
            tracing::info!(target: "wordperch_plugins", "plugin {id} action failed: {why}");
            return error(StatusCode::BAD_GATEWAY, "plugin_failed");
        }
    };
    match ViewNode::from_json(&tree) {
        Ok(node) if node.problems(&view.actions).is_empty() => private_json(
            StatusCode::OK,
            &ViewOut {
                plugin: id.to_owned(),
                plugin_name: running.name().to_owned(),
                view: view.id.clone(),
                node: node.to_raw(),
            },
        ),
        _ => {
            tracing::info!(
                target: "wordperch_plugins",
                "plugin {id} view {} answered with a view outside the catalog's limits", view.id
            );
            twice(error(StatusCode::BAD_GATEWAY, "plugin_failed"))
        }
    }
}

/// A refusal Kotlin makes after making the reply private, so `call.error` adds the headers again.
fn twice(mut reply: Response) -> Response {
    private(reply.headers_mut());
    reply
}
