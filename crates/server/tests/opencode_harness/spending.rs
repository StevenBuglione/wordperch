use super::super::support::router::PAID;
use crate::*;
use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers::{Failure, TaskResult, routes};

const FOR_ONE_REQUEST: &str = "0.01";
const FOR_ONE_ANSWER: i64 = 20_000;

fn paid(world: &World) -> OpenCodeProvider {
    let limit = Decimal::parse(FOR_ONE_REQUEST).unwrap();
    let route = RouterRoute::new(PAID, ANY, limit, Retention::ZeroData).unwrap();
    let openrouter = OpenRouter::new(Arc::<Keys>::clone(&world.keys), route, &world.stand_in.base, false)
        .reconciliation(Reconciliation {
            reads: 1,
            pause: Duration::from_millis(20),
        });
    OpenCodeProvider::new(openrouter, world.hosting.clone(), Arc::clone(&world.relay), None).seconds(10)
}

fn step(number: u32, cost: &str) -> String {
    let mut entry: Value = serde_json::from_str(&completion(&format!("gen-1766000000-{number:016}"), 200)).unwrap();
    *entry.pointer_mut("/usage/cost").unwrap() = serde_json::from_str(cost).unwrap();
    line(&entry)
}

fn over_the_limit() -> String {
    line(&json!({"method": "POST", "path": "/api/v1/chat/completions", "decision": "deny", "reason": "limit"}))
}

fn scripted(world: &World, costs: &[&str], refused: bool) {
    let mut log = Vec::new();
    for (number, cost) in (1_u32..).zip(costs) {
        log.push(step(number, cost));
        let last = !refused && usize::try_from(number).unwrap() == costs.len();
        let mut record = router::record(&format!("gen-1766000000-{number:016}"), PAID, 120, 30, cost);
        *record.pointer_mut("/data/finish_reason").unwrap() = json!(if last { "stop" } else { "tool_calls" });
        world.stand_in.queue("/generation", 200, &record);
    }
    if refused {
        log.push(over_the_limit());
    }
    let chosen = format!("wordperch/{PAID}");
    world.engine.script(&id(RELAY), relay(&log));
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&chosen], &chosen), &answer()));
}

async fn ran(costs: &[&str], refused: bool) -> (World, Vec<String>, Result<TaskResult, Failure>) {
    let world = world().await;
    scripted(&world, costs, refused);
    let named = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&named);
    let mut request = explain();
    request.max_cost = Some(FOR_ONE_ANSWER);
    request.on_reference = Arc::new(move |id: &str| kept.lock().unwrap().push(id.to_owned()));
    let result = paid(&world).run(request).await;
    let named = named.lock().unwrap().clone();
    (world, named, result)
}

#[tokio::test]
async fn steps_may_cost_more_together_than_one_request_may() {
    let (world, _, result) = ran(&["0.004", "0.005", "0.006"], false).await;
    assert_eq!(result.unwrap().usage.cost, Some(15_000));
    let created = world.engine.created();
    let command = created.first().unwrap().pointer("/Cmd").unwrap().to_string();
    assert!(
        command.ends_with(r#""-request-limit","0.01","-answer-limit","0.02"]"#),
        "{command}"
    );
}

#[tokio::test]
async fn one_request_that_cost_more_than_one_may_is_not_an_answer() {
    let (_world, _, result) = ran(&["0.002", "0.011"], false).await;
    let failure = result.unwrap_err();
    assert_eq!(failure.problem, Problem::Failed);
    assert!(failure.detail.unwrap().contains("more than one request may"));
}

#[tokio::test]
async fn an_answer_that_cost_more_than_the_reader_allowed_is_not_an_answer() {
    let (_world, _, result) = ran(&["0.007", "0.007", "0.007"], false).await;
    let failure = result.unwrap_err();
    assert_eq!(failure.problem, Problem::Failed);
    assert!(failure.detail.unwrap().contains("more than one answer may"));
}

#[tokio::test]
async fn a_first_step_over_the_limit_sends_nothing_and_a_later_one_never_counts_as_free() {
    let (_world, _, result) = ran(&[], true).await;
    assert!(result.unwrap_err().problem.refusal());
    let (_world, named, result) = ran(&["0.004", "0.005"], true).await;
    let failure = result.unwrap_err();
    assert_eq!(failure.problem, Problem::Failed);
    assert!(!failure.problem.refusal());
    assert_eq!(named, Vec::<String>::new(), "one step's record would stand for both");
}

#[tokio::test]
async fn a_stopped_answer_with_several_steps_counts_at_the_readers_whole_limit() {
    let world = world().await;
    scripted(&world, &["0.004", "0.005"], true);
    world.stand_in.fix(
        "/generation",
        200,
        &router::record(&generation(), PAID, 120, 30, "0.004"),
    );
    let (_dir, store) = support::store::store();
    store
        .write(|tx| {
            tx.execute_batch(
                r#"INSERT INTO ai_preference(principal_id,revision,settings) VALUES('ann',1,'{"openRouterFreeOnly":false}');
                INSERT INTO reader_spend_consent(principal_id,provider,per_task,daily,currency,accepted_at,revision)
                    VALUES('ann','openrouter',20000,30000,'USD',1,1);"#,
            )
            .map_err(wordperch_store::Error::from)
        })
        .unwrap();
    let tasks = Tasks::new(Arc::clone(&store));
    let readers = ReaderProviders::new(Arc::new(paid(&world)));
    let route = routes::open_router(support::store::entry("openrouter", readers), PAID.into());
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    let call = support::store::call(&route, "explain", 1);
    let ended = gate::run_task::<Domains>(&gated, &route, call, explain(), false).await;
    assert!(
        matches!(ended, Err(wordperch_store::Error::Failure("openrouter_failed"))),
        "{ended:?}"
    );
    let spent = || store.read(|db| gate::spent(db, "ann", "openrouter", 0)).unwrap();
    assert_eq!(spent(), FOR_ONE_ANSWER);

    let mut second = support::store::call(&route, "explain", 1);
    second.operation = Some("5eedd100-0000-4000-8000-0000000000a2".into());
    let ended = gate::run_task::<Domains>(&gated, &route, second, explain(), false).await;
    assert!(
        matches!(ended, Err(wordperch_store::Error::Failure("intelligence_limit_spend"))),
        "{ended:?}"
    );
}
