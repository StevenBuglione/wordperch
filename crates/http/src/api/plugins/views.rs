use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use wordperch_core::utf16::utf16_len;
use wordperch_plugins_api::host::Host as _;
use wordperch_plugins_api::manifest::LIBRARY_READ;
use wordperch_plugins_api::running::{CALL_TIMEOUT, CallError, RENDER_TIMEOUT, Running};
use wordperch_plugins_api::types::{Access, BookQuery, View, ViewAction, ViewRequest, ViewSlot};
use wordperch_plugins_api::view::{ViewNode, ViewOut};
use wordperch_store::Error;

use super::{Plugins, Who, caller, signed_in_reader, source_request, trusted_mutation};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::{error, private, private_json, query};

fn slot(name: Option<&str>) -> Option<ViewSlot> {
    match name? {
        "home" => Some(ViewSlot::Home),
        "book_detail" => Some(ViewSlot::BookDetail),
        "settings" => Some(ViewSlot::Settings),
        "reader" => Some(ViewSlot::Reader),
        _ => None,
    }
}

fn about_a_book(slot: ViewSlot) -> bool {
    matches!(slot, ViewSlot::BookDetail | ViewSlot::Reader)
}

struct Viewer {
    who: Who,
    owner: bool,
}

impl Viewer {
    async fn of<S: Services>(api: &Arc<Api<S>>, parts: &Parts, slot: ViewSlot, who: Who) -> Result<Self, Stop> {
        let owner = matches!(who, Who::Owner);
        let who = if owner && about_a_book(slot) {
            signed_in_reader(api, parts).await?
        } else {
            who
        };
        Ok(Self { who, owner })
    }

    fn may_see(&self, view: &View) -> bool {
        self.owner || view.access != Access::Owner
    }
}

#[derive(Serialize)]
struct Views {
    views: Vec<ViewOut>,
}

pub(super) async fn list<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
) -> Result<Response, Stop> {
    let Some(slot) = slot(query(&parts.uri, "slot").as_deref()) else {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_view_slot",
        )));
    };
    let viewer = Viewer::of(api, parts, slot, caller(api, parts).await?).await?;
    let who = &viewer.who;
    let book_id = query(&parts.uri, "book");
    let href = query(&parts.uri, "href").filter(|h| slot == ViewSlot::Reader && utf16_len(h) <= 512);
    let book = view_book(api, plugins, slot, who, book_id.as_deref()).await?;
    let gate = who.gate(plugins).await?;
    let mut views = Vec::new();
    for running in plugins.host.running() {
        if !gate.serves(running.id()) {
            continue;
        }
        for view in &running.contributions().views {
            if view.slot != slot || !viewer.may_see(view) {
                continue;
            }
            let request = ViewRequest {
                caller: who.plugin(),
                book: readable(&*running, book.as_ref()),
                book_id: book_id.clone(),
                href: href.clone(),
            };
            if let Some(shown) = render(&*running, who, view, request).await {
                views.push(shown);
            }
        }
    }
    Ok(private_json(StatusCode::OK, &Views { views }))
}

async fn render(running: &impl Running, who: &Who, view: &View, request: ViewRequest) -> Option<ViewOut> {
    let id = running.id();
    let tree = match running.render(&who.plugin(), &view.id, request, RENDER_TIMEOUT).await {
        Ok(tree) => tree?,
        Err(CallError::Unavailable | CallError::Timeout) => return None,
        Err(CallError::Failed(why)) => {
            tracing::info!(target: "wordperch_plugins", plugin = %id, why, "a plugin's view failed");
            return None;
        }
    };
    let node = match ViewNode::from_json(&tree) {
        Ok(node) => node,
        Err(why) => {
            tracing::info!(target: "wordperch_plugins", plugin = %id, view = view.id, %why, "a plugin's view was dropped");
            return None;
        }
    };
    let problems = node.problems(&view.actions);
    if !problems.is_empty() {
        let first: Vec<&str> = problems.iter().take(3).map(String::as_str).collect();
        tracing::info!(target: "wordperch_plugins", plugin = %id, view = view.id, problems = first.join("; "), "a plugin's view was dropped");
        return None;
    }
    Some(ViewOut {
        plugin: id.to_owned(),
        plugin_name: running.name().to_owned(),
        view: view.id.clone(),
        node: node.to_raw(),
    })
}

fn readable(running: &impl Running, book: Option<&BookQuery>) -> Option<BookQuery> {
    book.filter(|_| running.granted().contains(LIBRARY_READ)).cloned()
}

async fn view_book<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    slot: ViewSlot,
    who: &Who,
    book: Option<&str>,
) -> Result<Option<BookQuery>, Stop> {
    if !about_a_book(slot) {
        return Ok(None);
    }
    let failure = |code| Stop::Fail(Error::Failure(code));
    let id = book.ok_or_else(|| failure("book_not_found"))?;
    if !api.serves_library().await {
        return Err(failure("reader_unavailable"));
    }
    let Who::Reader { reader, .. } = who else {
        return Err(failure("sign_in_required"));
    };
    let title = crate::api::book::with_book_titled(api, reader, id).await?;
    plugins.books.saw(&reader.grant.id, id);
    Ok(Some(BookQuery {
        title,
        authors: Vec::new(),
        isbn: None,
        language: None,
    }))
}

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

pub(super) async fn act<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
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
    let viewer = Viewer::of(api, &call.parts, slot, who).await?;
    let who = &viewer.who;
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
    let book = view_book(api, plugins, slot, who, input.book.as_deref()).await?;
    if !viewer.may_see(&view) {
        return Ok(twice(error(StatusCode::FORBIDDEN, "owner_required")));
    }
    if !view.actions.contains(&input.action) {
        return Ok(twice(error(StatusCode::UNPROCESSABLE_ENTITY, "undeclared_view_action")));
    }
    let action = ViewAction {
        action: input.action,
        request: ViewRequest {
            caller: who.plugin(),
            book: readable(&*running, book.as_ref()),
            book_id: input.book,
            href: input.href.filter(|_| slot == ViewSlot::Reader),
        },
        on: input.on,
        value: input.value,
    };
    let answer = running.act(&who.plugin(), &view.id, action, CALL_TIMEOUT).await;
    Ok(acted(&*running, &view, answer))
}

fn acted(running: &impl Running, view: &View, answer: Result<Option<String>, CallError>) -> Response {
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
            tracing::info!(target: "wordperch_plugins", plugin = %id, why, "a plugin's action failed");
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
                plugin = %id,
                view = view.id,
                "a plugin's view is outside the catalog's limits"
            );
            twice(error(StatusCode::BAD_GATEWAY, "plugin_failed"))
        }
    }
}

fn twice(mut reply: Response) -> Response {
    private(reply.headers_mut());
    reply
}
