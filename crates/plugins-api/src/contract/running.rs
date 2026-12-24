use std::fmt::Debug;
use std::time::Duration;

use serde_json::Value;
use wordperch_core::db::Db;

use super::{Bench, GREETER, GREETER_PERMISSIONS, OTHER, READER, VIEWS, approved, developing, held, some};
use crate::host::Host;
use crate::library::Caller;
use crate::running::{CALL_TIMEOUT, CallError, LOOKUP_TIMEOUT, RENDER_TIMEOUT, Running};
use crate::types::{Access, BookQuery, Method, Request, ViewAction, ViewRequest, ViewSlot};
use crate::view::ViewNode;

fn request(caller: &Caller, path: &str, parameters: &[(&str, &str)]) -> Request {
    Request {
        method: Method::Get,
        path: path.to_owned(),
        caller: caller.clone(),
        path_parameters: parameters
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
        query: Vec::new(),
        body: None,
    }
}

pub(crate) async fn greet<R: Running>(
    running: &R,
    caller: &Caller,
) -> Result<Result<(String, i64), CallError>, String> {
    let answer = match running
        .handle(
            caller,
            request(caller, "hello/{name}", &[("name", "Ada")]),
            CALL_TIMEOUT,
        )
        .await
    {
        Ok(answer) => answer,
        Err(error) => return Ok(Err(error)),
    };
    assert_eq!(answer.status, 200, "{answer:?}");
    let body: Value = held("a JSON body", serde_json::from_str(&some("a body", answer.body)?))?;
    let greeting = some("a greeting", body.get("greeting").and_then(Value::as_str))?;
    let calls = some("a count", body.get("calls").and_then(Value::as_i64))?;
    Ok(Ok((greeting.to_owned(), calls)))
}

fn asked(caller: &Caller) -> ViewRequest {
    ViewRequest {
        caller: caller.clone(),
        book: None,
        book_id: None,
        href: None,
    }
}

fn shown(step: &str, json: Result<Option<String>, CallError>) -> Result<ViewNode, String> {
    held(step, ViewNode::from_json(&some(step, held(step, json)?)?))
}

fn count(node: &ViewNode) -> Option<String> {
    let ViewNode::Section { children, .. } = node else {
        return None;
    };
    children.iter().find_map(|child| match child {
        ViewNode::Row { label, value } if label == "Count" => Some(value.clone()),
        ViewNode::Section { .. }
        | ViewNode::Text { .. }
        | ViewNode::Row { .. }
        | ViewNode::Chips { .. }
        | ViewNode::Link { .. }
        | ViewNode::Button { .. }
        | ViewNode::Progress { .. }
        | ViewNode::Action { .. }
        | ViewNode::Toggle { .. }
        | ViewNode::Choice { .. } => None,
    })
}

pub async fn an_endpoint_answers_with_its_parameters_and_storage<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    let running = some("running", host.plugin(GREETER))?;
    let contributions = running.contributions();
    let routes: Vec<(Method, &str, Access)> = contributions
        .endpoints
        .iter()
        .map(|endpoint| (endpoint.method, endpoint.path.as_str(), endpoint.access))
        .collect();
    assert!(
        routes.contains(&(Method::Get, "hello/{name}", Access::Reader)),
        "{routes:?}"
    );
    let views: Vec<(&str, ViewSlot)> = contributions.views.iter().map(|v| (v.id.as_str(), v.slot)).collect();
    assert_eq!(views, [("greeting", ViewSlot::Home)]);
    let reader = Caller::person(READER);
    assert_eq!(greet(&*running, &reader).await?, Ok(("Hello, Ada".into(), 1)));
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 2))
    );
    let missing = running
        .handle(&reader, request(&reader, "nowhere", &[]), CALL_TIMEOUT)
        .await;
    assert!(matches!(missing, Err(CallError::Failed(_))), "{missing:?}");
    host.close().await;
    Ok(())
}

pub async fn a_call_past_its_limit_times_out<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    let running = some("running", host.plugin(GREETER))?;
    let slow = running
        .handle(
            &Caller::ServerCode,
            request(&Caller::ServerCode, "slow", &[]),
            Duration::from_millis(200),
        )
        .await;
    assert_eq!(slow, Err(CallError::Timeout));
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 1)),
        "the plugin answers again after a timeout"
    );
    host.close().await;
    Ok(())
}

pub async fn views_render_and_act_for_each_caller<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.views, VIEWS, &[]).await?;
    let running = some("running", host.plugin(VIEWS))?;
    let counter = some(
        "the counter view",
        running.contributions().views.iter().find(|view| view.id == "counter"),
    )?;
    assert_eq!((counter.slot, counter.access), (ViewSlot::Settings, Access::Reader));
    let actions = counter.actions.clone();
    let ann = Caller::person(READER);
    let bob = Caller::person(OTHER);
    let first = shown(
        "render",
        running.render(&ann, "counter", asked(&ann), RENDER_TIMEOUT).await,
    )?;
    assert_eq!(count(&first).as_deref(), Some("0"));
    assert_eq!(first.problems(&actions), Vec::<String>::new());
    let add = ViewAction {
        action: "add".into(),
        request: asked(&ann),
        on: None,
        value: None,
    };
    let added = shown("act", running.act(&ann, "counter", add, RENDER_TIMEOUT).await)?;
    assert_eq!(count(&added).as_deref(), Some("1"));
    let theirs = shown(
        "render for another",
        running.render(&bob, "counter", asked(&bob), RENDER_TIMEOUT).await,
    )?;
    assert_eq!(
        count(&theirs).as_deref(),
        Some("0"),
        "each reader keeps their own count"
    );
    let unsafe_view = shown(
        "an unsafe view",
        running.render(&ann, "unsafe", asked(&ann), RENDER_TIMEOUT).await,
    )?;
    assert!(
        !unsafe_view.problems(&[]).is_empty(),
        "the host returns the tree for judging"
    );
    assert_eq!(
        held(
            "an unknown view",
            running.render(&ann, "nowhere", asked(&ann), RENDER_TIMEOUT).await
        )?,
        None
    );
    host.close().await;
    Ok(())
}

pub async fn lookups_and_assistants_a_plugin_lacks_answer_emptily<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    let running = some("running", host.plugin(GREETER))?;
    let contributions = running.contributions();
    assert!(contributions.metadata_sources.is_empty() && contributions.reading_assistants.is_empty());
    let query = BookQuery {
        title: "A Synthetic Book".into(),
        authors: vec!["Ada Example".into()],
        isbn: None,
        language: Some("en".into()),
    };
    assert_eq!(running.lookup("nowhere", &query, LOOKUP_TIMEOUT).await, Ok(Vec::new()));
    assert_eq!(
        running.ready(&Caller::ServerCode, "nobody", CALL_TIMEOUT).await,
        Ok(false)
    );
    host.close().await;
    Ok(())
}
