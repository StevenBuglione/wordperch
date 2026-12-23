use std::sync::Arc;

use serde_json::json;
use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::providers::TaskRequest;
use wordperch_intelligence::providers::readers::ReaderProviders;
use wordperch_intelligence::providers::routes;
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_server::Domains;
use wordperch_store::Error;

use super::super::{
    MODEL, OPENCODE, PASSAGE, RELAY, World, agent, chunk, completion, generation, id, pinned, relay, reply, router,
    session, support, world,
};

fn silent(world: &World, said: &[&str]) {
    let answer = generation();
    world.engine.script(&id(RELAY), relay(&[completion(&answer, 200)]));
    let mut turn: Vec<String> = said.iter().map(|text| chunk(text)).collect();
    turn.push(reply(2, &json!({"stopReason": "end_turn"})));
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &turn));
    let record = router::record(&answer, MODEL, 120, 30, "0");
    world.stand_in.queue("/generation", 200, &record);
}

#[tokio::test]
async fn a_blank_answer_from_openrouter_is_empty_and_not_a_provider_that_failed() {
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
    store
        .write(|tx| {
            let accepted = r#"{"openRouterFreeAcceptedAt":1797268100}"#;
            tx.execute(
                "INSERT INTO ai_preference(principal_id,revision,settings) VALUES('ann',1,?)",
                [accepted],
            )
            .map_err(Error::from)
        })
        .unwrap();
    for (at, said) in [&[][..], &[" ", "\n"][..], &["[7]"][..]].into_iter().enumerate() {
        silent(&world, said);
        let mut request = TaskRequest::new("ann", "ask", vec![PASSAGE.into()]);
        request.question = Some("Why does Elinor go so early?".into());
        request.prose = true;
        let mut call = support::store::call(&route, "ask", 1);
        call.operation = Some(format!("5eedd100-0000-4000-8000-0000000000b{at}"));
        let ended = gate::run_task::<Domains>(&gated, &route, call, request, false).await;
        assert!(
            matches!(ended, Err(Error::Failure("ai_answer_empty"))),
            "{said:?}: {ended:?}"
        );
    }
}
