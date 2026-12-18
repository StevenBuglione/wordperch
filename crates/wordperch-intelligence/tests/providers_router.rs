//! Readers' OpenRouter keys (Kotlin `OpenRouterProviderTest`) against a stand-in for OpenRouter's JSON API on this
//! machine's loopback. No real host is contacted, and every key is synthetic and built from pieces.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod keys;
    pub(crate) mod router;
}

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use support::keys::Keys;
use support::router::{self, MODEL, PAID, Router};
use wordperch_intelligence::providers::router::{
    ANY, Answer, Decimal, OpenRouter, Reconciliation, Retention, RouterRoute, catalogue,
};
use wordperch_intelligence::providers::{AccountProvider, AccountStatus, Disconnection, Draft, Problem, TaskRequest};

const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";

fn route(model: &str, retention: Retention) -> RouterRoute {
    RouterRoute::new(model, ANY, Decimal::parse("0.01").unwrap(), retention).unwrap()
}

fn quick() -> Reconciliation {
    Reconciliation {
        reads: 3,
        pause: Duration::from_millis(20),
    }
}

fn provider(stand_in: &Router, keys: Arc<Keys>, model: &str, free_only: bool) -> OpenRouter {
    let retention = if model.ends_with(":free") {
        Retention::FreeSample
    } else {
        Retention::ZeroData
    };
    OpenRouter::new(keys, route(model, retention), &stand_in.base, free_only).reconciliation(quick())
}

fn explain() -> TaskRequest {
    TaskRequest::new("ann", "explain", vec![PASSAGE.into()])
}

fn generation() -> String {
    format!("gen-{}-{}", 1_766_000_000, "5eedc0de".repeat(2))
}

#[tokio::test]
async fn a_pasted_key_is_checked_with_openrouter_once_before_it_is_kept() {
    let stand_in = Router::start().await;
    let keys = Arc::new(Keys::default());
    let openrouter = provider(&stand_in, Arc::clone(&keys), MODEL, true);
    assert_eq!(openrouter.status("ann").await.unwrap(), AccountStatus::SignedOut);
    let sign_in = openrouter.begin_sign_in("ann").await.unwrap();
    assert_eq!(sign_in.authorize_url(), "https://openrouter.ai/settings/keys");
    assert_eq!(sign_in.domain(), "openrouter.ai");

    // A misshapen paste is described by its shape, and nothing reaches OpenRouter.
    let short = format!("sk-or-v1-{}", "5e".repeat(4));
    let refused = sign_in.prepare(&short).unwrap_err();
    assert_eq!(refused.problem, Problem::SignInCodeFormat);
    assert!(!refused.detail.unwrap().contains(&short));
    assert_eq!(stand_in.seen(), []);

    let key = sign_in.prepare(&format!("  {}\n", router::good())).unwrap();
    assert_eq!(sign_in.submit(key.clone()).await.unwrap(), AccountStatus::Connected);
    assert_eq!(keys.get("ann"), Some((router::good(), false)));
    assert_eq!(stand_in.seen().len(), 1);
    assert_eq!(stand_in.seen()[0].target, "/key");
    assert_eq!(stand_in.seen()[0].bearer, router::good());
    // Once only.
    assert_eq!(sign_in.submit(key).await.unwrap_err().problem, Problem::SignInFailed);
    assert_eq!(stand_in.seen().len(), 1);
    assert_eq!(openrouter.status("ann").await.unwrap(), AccountStatus::Connected);

    assert_eq!(openrouter.disconnect("ann").await.unwrap(), Disconnection::Removed);
    assert_eq!(keys.get("ann"), None);
    assert_eq!(openrouter.status("ann").await.unwrap(), AccountStatus::SignedOut);
}

#[tokio::test]
async fn a_key_openrouter_refuses_or_that_can_spend_without_bound_is_not_kept() {
    let stand_in = Router::start().await;
    let keys = Arc::new(Keys::default());
    let openrouter = provider(&stand_in, Arc::clone(&keys), MODEL, true);
    let attempt = |key: String| {
        let openrouter = openrouter.clone();
        async move {
            let sign_in = openrouter.begin_sign_in("ann").await.unwrap();
            let prepared = sign_in.prepare(&key).unwrap();
            sign_in.submit(prepared).await.unwrap_err()
        }
    };
    let failure = attempt(router::refused()).await;
    assert_eq!(failure.problem, Problem::SignInFailed);
    assert!(!failure.to_string().contains(&router::refused()));

    stand_in.queue("/key", 200, &router::key_limits(&serde_json::Value::Null));
    assert_eq!(attempt(router::good()).await.problem, Problem::Credit);

    let mut management = router::key_limits(&json!(0.5));
    management["data"]["is_management_key"] = json!(true);
    stand_in.queue("/key", 200, &management);
    assert_eq!(attempt(router::good()).await.problem, Problem::Account);

    let mut organization = router::key_limits(&json!(0.5));
    organization["data"]["organization_id"] = json!("org-synthetic");
    stand_in.queue("/key", 200, &organization);
    assert_eq!(attempt(router::good()).await.problem, Problem::Account);
    assert_eq!(keys.get("ann"), None);
}

#[tokio::test]
async fn preparing_checks_the_key_the_account_filter_and_the_endpoint_before_anything_is_sent() {
    let stand_in = Router::start().await;
    let openrouter = provider(&stand_in, Keys::with("ann", &router::good()), MODEL, true);
    let prepared = openrouter.prepare(&explain()).await.unwrap();
    let paths: Vec<String> = stand_in.seen().into_iter().map(|s| s.target).collect();
    assert_eq!(paths, ["/key", "/models/user", &format!("/models/{MODEL}/endpoints")]);
    assert!(
        stand_in
            .seen()
            .iter()
            .all(|s| s.method == "GET" && s.bearer == router::good())
    );
    assert_eq!(prepared.model, MODEL);
    assert_eq!(prepared.ceiling, Decimal::ZERO);
    assert!(prepared.free_only);
    let pinned = prepared.pinned();
    assert_eq!(pinned["provider"]["only"], json!(["synthetic"]));
    assert_eq!(pinned["provider"]["allow_fallbacks"], json!(false));
    assert_eq!(pinned["provider"]["data_collection"], json!("allow"));
    assert_eq!(pinned["max_tokens"], json!(600));
    assert!(pinned.get("messages").is_none() && pinned.get("model").is_none());
    assert!(prepared.prompt().contains(PASSAGE));
    // The key is never in what a harness is given, or in a log line.
    assert!(!pinned.to_string().contains("sk-or-"));
    assert!(!prepared.prompt().contains("sk-or-"));
    assert!(!format!("{prepared:?} {:?}", prepared.key).contains("sk-or-"));
}

#[tokio::test]
async fn a_route_that_cant_run_is_refused_before_sending() {
    let stand_in = Router::start().await;
    // A priced endpoint, when readers run only free models.
    let paid = provider(&stand_in, Keys::with("ann", &router::good()), PAID, true);
    assert_eq!(
        paid.prepare(&explain()).await.unwrap_err().problem,
        Problem::Unavailable
    );
    // The account's privacy settings exclude the model.
    stand_in.queue("/models/user", 200, &json!({"data": [{"id": "synthetic/other"}]}));
    let free = provider(&stand_in, Keys::with("ann", &router::good()), MODEL, true);
    assert_eq!(free.prepare(&explain()).await.unwrap_err().problem, Problem::Account);
    // Another model than the route's.
    let mut other = explain();
    other.model = Some(PAID.into());
    assert_eq!(free.prepare(&other).await.unwrap_err().problem, Problem::Unsupported);
    // A task OpenRouter doesn't run.
    let unknown = TaskRequest::new("ann", "translate", vec![PASSAGE.into()]);
    assert_eq!(free.prepare(&unknown).await.unwrap_err().problem, Problem::Unsupported);
    // No key.
    let signed_out = provider(&stand_in, Arc::new(Keys::default()), MODEL, true);
    assert_eq!(
        signed_out.prepare(&explain()).await.unwrap_err().problem,
        Problem::SignedOut
    );
}

#[tokio::test]
async fn a_key_openrouter_refuses_later_signs_the_reader_out() {
    let stand_in = Router::start().await;
    let keys = Keys::with("ann", &router::refused());
    let openrouter = provider(&stand_in, Arc::clone(&keys), MODEL, true);
    let failure = openrouter.prepare(&explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::SignedOut);
    assert!(!failure.to_string().contains("sk-or-"));
    assert_eq!(keys.get("ann").map(|(_, refused)| refused), Some(true));
    assert_eq!(openrouter.status("ann").await.unwrap(), AccountStatus::SignedOut);
}

#[tokio::test]
async fn a_completion_settles_once_openrouters_record_matches_it() {
    let stand_in = Router::start().await;
    let openrouter = provider(&stand_in, Keys::with("ann", &router::good()), MODEL, true);
    let prepared = openrouter.prepare(&explain()).await.unwrap();
    let id = generation();
    let content = json!({"meaning": "Elinor goes early, as the letter told her to.", "evidence": "walked to the harbour at dawn"});
    let answer = Answer {
        id: id.clone(),
        content: content.to_string(),
        input: 120,
        output: 30,
        cost: Decimal::ZERO,
        reasoning: String::new(),
    };
    // The record appears on the second read.
    stand_in.queue("/generation", 404, &json!({"error": {"code": 404}}));
    stand_in.queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let result = openrouter.settle(&prepared, &answer).await.unwrap();
    assert!(matches!(result.draft, Draft::Explanation { .. }));
    assert_eq!(result.usage.reference.as_deref(), Some(id.as_str()));
    assert_eq!(
        (result.usage.input_units, result.usage.output_units, result.usage.cost),
        (Some(120), Some(30), Some(0))
    );
    assert!(!result.usage.estimated);
    let reads = stand_in
        .seen()
        .into_iter()
        .filter(|s| s.target == format!("/generation?id={id}"))
        .count();
    assert_eq!(reads, 2);

    // A record that doesn't match the reply leaves the outcome unknown.
    stand_in.queue("/generation", 200, &router::record(&id, MODEL, 121, 30, "0"));
    assert_eq!(
        openrouter.settle(&prepared, &answer).await.unwrap_err().problem,
        Problem::OutcomeUnknown
    );
    // No record at all.
    stand_in.fix("/generation", 404, &json!({}));
    assert_eq!(
        openrouter.settle(&prepared, &answer).await.unwrap_err().problem,
        Problem::OutcomeUnknown
    );
}

#[tokio::test]
async fn usage_is_read_from_openrouters_record_without_sending() {
    let stand_in = Router::start().await;
    let openrouter = provider(&stand_in, Keys::with("ann", &router::good()), PAID, false);
    let id = generation();
    stand_in.queue("/generation", 404, &json!({}));
    assert_eq!(openrouter.usage("ann", &id).await.unwrap(), None);
    stand_in.queue("/generation", 200, &router::record(&id, PAID, 10, 5, "0.0000015"));
    let usage = openrouter.usage("ann", &id).await.unwrap().unwrap();
    assert_eq!(usage.cost, Some(2));
    assert_eq!(usage.currency.as_deref(), Some("USD"));
    stand_in.queue("/generation", 200, &router::record(&id, "synthetic/other", 10, 5, "0"));
    assert_eq!(
        openrouter.usage("ann", &id).await.unwrap_err().problem,
        Problem::OutcomeUnknown
    );
    assert_eq!(
        openrouter.usage("ann", "not-a-generation").await.unwrap_err().problem,
        Problem::Unsupported
    );
    // Every read went out under the reader's own key, never anything else.
    assert!(
        stand_in
            .seen()
            .iter()
            .all(|s| s.method == "GET" && s.bearer == router::good())
    );
}

#[tokio::test]
async fn the_route_itself_never_runs_a_task() {
    let stand_in = Router::start().await;
    let openrouter = provider(&stand_in, Keys::with("ann", &router::good()), MODEL, true);
    assert_eq!(
        openrouter.run(explain()).await.unwrap_err().problem,
        Problem::Unavailable
    );
    assert_eq!(stand_in.seen(), []);
}

#[tokio::test]
async fn the_public_catalogue_is_fetched_without_a_key() {
    let stand_in = Router::start().await;
    stand_in.fix("/models", 200, &json!({"data": [{"id": MODEL}]}));
    let fetch = catalogue(format!("{}/models", stand_in.base));
    let body = fetch().await.unwrap();
    assert!(body.contains(MODEL));
    assert_eq!(stand_in.seen()[0].bearer, "");
    stand_in.fix("/models", 500, &json!({}));
    assert_eq!(fetch().await, None);
}
