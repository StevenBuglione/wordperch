use crate::*;

#[tokio::test]
async fn openrouters_rate_limit_on_every_completion_is_quota() {
    let world = world().await;
    world
        .engine
        .script(&id(RELAY), relay(&[completion(&generation(), 429)]));
    let transcript = agent(&session(&[&pinned()], &pinned()), &[]).held();
    world.engine.script(&id(OPENCODE), transcript);
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::Quota);
    assert_eq!(world.outcomes(), ["failed"]);
}

fn numbered(number: u32) -> String {
    format!("gen-1766000000-{number:016}")
}

fn ended(id: &str, reason: &str) -> Value {
    let mut record = router::record(id, MODEL, 120, 30, "0");
    *record.pointer_mut("/data/finish_reason").unwrap() = json!(reason);
    record
}

async fn settled(
    ends: &[(&str, &str)],
) -> (
    World,
    Result<wordperch_providers::TaskResult, wordperch_providers::Failure>,
) {
    let world = world().await;
    let log: Vec<String> = ends.iter().map(|(id, _)| completion(id, 200)).collect();
    world.engine.script(&id(RELAY), relay(&log));
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    for (id, reason) in ends {
        world.stand_in.queue("/generation", 200, &ended(id, reason));
    }
    let result = world.provider().run(explain()).await;
    (world, result)
}

#[tokio::test]
async fn an_answer_that_used_tools_settles_on_the_records_of_all_its_completions() {
    let ids = [numbered(1), numbered(2), numbered(3)];
    let (world, result) = settled(&[(&ids[0], "tool_calls"), (&ids[1], "tool_calls"), (&ids[2], "stop")]).await;
    let usage = result.unwrap().usage;
    assert_eq!((usage.input_units, usage.output_units), (Some(360), Some(90)));
    assert_eq!(
        (usage.cost, usage.reference.as_deref()),
        (Some(0), Some(ids[2].as_str()))
    );
    assert_eq!(world.outcomes(), ["completed"]);
}

#[tokio::test]
async fn an_answer_whose_last_completion_asked_for_a_tool_is_not_an_answer() {
    let ids = [numbered(1), numbered(2)];
    let (world, result) = settled(&[(&ids[0], "tool_calls"), (&ids[1], "tool_calls")]).await;
    let failure = result.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert!(failure.detail.unwrap().contains("doesn't match its reply"));
    assert_eq!(world.outcomes(), ["failed"]);
}

#[tokio::test]
async fn one_record_never_stands_for_two_completions() {
    let one = numbered(1);
    let (_world, result) = settled(&[(&one, "stop"), (&one, "stop")]).await;
    let failure = result.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert!(failure.detail.unwrap().contains("one record for two completions"));
}

#[tokio::test]
async fn a_second_completion_without_its_own_record_leaves_the_outcome_unknown() {
    let world = world().await;
    let id = generation();
    world
        .engine
        .script(&self::id(RELAY), relay(&[completion(&id, 200), completion(&id, 200)]));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
}

#[tokio::test]
async fn a_completion_logged_as_the_relay_drains_still_counts() {
    let world = world().await;
    let (id, last) = (generation(), numbered(2));
    let late = [completion(&last, 200)];
    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 200)], Some(&late)));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&last, MODEL, 120, 30, "0"));
    let usage = world.provider().run(explain()).await.unwrap().usage;
    assert_eq!((usage.input_units, usage.output_units), (Some(240), Some(60)));
    assert_eq!(usage.reference.as_deref(), Some(last.as_str()));
    let stops: Vec<String> = world
        .engine
        .requests()
        .iter()
        .filter(|r| r.line() == "POST /containers/c1/stop")
        .map(|r| r.target.clone())
        .collect();
    assert_eq!(stops, ["/containers/c1/stop?t=10"]);
    assert!(!world.engine.killed().contains(&"c1".to_owned()));
    assert_eq!(world.engine.containers(), 0);
}

#[tokio::test]
async fn a_relay_that_does_not_drain_leaves_the_outcome_unknown() {
    let world = world().await;
    let id = generation();
    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 200)], None));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(failure.detail.as_deref(), Some(opencode::relay::UNDRAINED));
    assert_eq!(world.engine.stopped(), ["c1"]);
    assert!(world.engine.killed().contains(&"c1".to_owned()));
    assert_eq!(world.outcomes(), ["failed"]);

    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 429)], None));
    let transcript = agent(&session(&[&pinned()], &pinned()), &[]).held();
    world.engine.script(&self::id(OPENCODE), transcript);
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(world.engine.containers(), 0);
}

#[tokio::test]
async fn a_relay_that_never_starts_is_unavailable() {
    let world = world().await;
    world.engine.script(&id(RELAY), Transcript::new(1).input());
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::Unavailable);
    assert_eq!(world.created_agents(), 0);
}
