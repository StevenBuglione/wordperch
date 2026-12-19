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

#[tokio::test]
async fn a_second_completion_leaves_the_outcome_unknown() {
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
    assert!(
        world
            .stand_in
            .seen()
            .iter()
            .all(|s| !s.target.starts_with("/generation"))
    );
}

#[tokio::test]
async fn a_completion_logged_as_the_relay_drains_still_counts() {
    let world = world().await;
    let id = generation();
    let late = [completion(&id, 200)];
    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 200)], Some(&late)));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(failure.detail.as_deref(), Some("OpenCode sent 2 completions, not one"));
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
