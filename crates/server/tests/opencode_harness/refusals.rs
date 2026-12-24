use std::sync::Arc;

use serde_json::json;
use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::providers::TaskRequest;
use wordperch_intelligence::providers::readers::ReaderProviders;
use wordperch_intelligence::providers::routes;
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_server::Domains;

use super::super::support::why::{everyday_turn, why};
use super::super::{
    MODEL, OPENCODE, PASSAGE, RELAY, agent, completion, generation, id, line, pinned, relay, session, support, world,
};

#[tokio::test]
async fn the_everyday_record_says_why_opencode_was_stopped_and_never_what_it_sent() {
    let world = world().await;
    let (_dir, store) = support::store::store();
    let tasks = Tasks::new(Arc::clone(&store));
    let readers = ReaderProviders::new(Arc::new(world.provider()));
    let route = routes::open_router(support::store::entry("openrouter", readers), MODEL.into());
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    support::store::accepts_free(&store);
    world
        .engine
        .script(&id(RELAY), relay(&[completion(&generation(), 200)]));
    let asks = line(&json!({"jsonrpc": "2.0", "id": 9, "method": "fs/read_text_file",
        "params": {"sessionId": "ses_5eed", "path": PASSAGE}}));
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &[asks]));
    let mut request = TaskRequest::new("ann", "ask", vec![PASSAGE.into()]);
    request.question = Some("Why does Elinor go so early?".into());
    request.prose = true;
    let call = support::store::call(&route, "ask", 1);
    let ended = gate::run_task::<Domains>(&gated, &route, call, request, false).await;
    assert!(ended.is_err(), "{ended:?}");
    let turn = everyday_turn();
    let told = why(&turn);
    assert_eq!(
        told[..4],
        [
            Some("openrouter_outcome_unknown"),
            Some("asked_for_a_tool"),
            Some("fs/read_text_file"),
            Some("wordperch-opencode")
        ]
    );
    assert!(told[4].is_some() && told[5].is_some(), "{turn:?}");
    assert!(!format!("{turn:?}").contains("Elinor"));
}
