use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_intelligence::voice::session::Limits;
use wordperch_providers::AccountProvider as _;
use wordperch_testkit::engine::Transcript;
use wordperch_voice_api::VoiceAgent;

use crate::world::{Device, World, conversation, forgetful, id, run, world};

const PATIENCE: Duration = Duration::from_secs(5);

fn count(world: &World, line: &str) -> usize {
    let requests = world.engine.requests();
    requests.iter().filter(|request| request.line() == line).count()
}

fn containers(world: &World, reference: &str) -> usize {
    let image = id(reference);
    let created = world.engine.created();
    created.iter().filter(|made| made["Image"] == json!(image)).count()
}

async fn agent(world: &World) -> Arc<dyn VoiceAgent> {
    Arc::new(world.provider.voice().await.in_band())
}

pub(crate) async fn until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < PATIENCE, "{what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn readied(world: &World) {
    let homes = containers(world, "wp/prepare:test");
    agent(world).await.stand_by("ann");
    until("a home is made", || {
        containers(world, "wp/prepare:test") > homes && world.engine.containers() == 0
    })
    .await;
}

async fn quiet(world: &World) {
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(world.engine.created(), Vec::<Value>::new());
    assert_eq!(world.engine.volumes(), Vec::<String>::new());
}

async fn connected(world: &World) -> Device {
    world.engine.queue(&world.image, conversation());
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device
}

async fn over(device: Device) {
    device.say(json!({"type": "end"})).await;
    device.session.await.unwrap();
}

#[tokio::test]
async fn a_home_made_early_is_empty_and_starts_nothing() {
    let world = world().await;
    world.link().await;
    readied(&world).await;
    assert_eq!(world.engine.volumes().len(), 1);
    assert_eq!(containers(&world, "wp/codex:test"), 0, "the program hasn't started");
    assert!(world.engine.inputs().is_empty(), "the sign-in isn't in it");
    assert!(world.turns.opened().is_empty(), "no tools token was given out");
    let made = &world.engine.created()[0];
    assert_eq!(made["HostConfig"]["NetworkMode"], "none");
}

#[tokio::test]
async fn a_call_takes_the_home_made_for_it_and_the_next_call_gets_another() {
    let world = world().await;
    world.link().await;
    readied(&world).await;
    let device = connected(&world).await;
    assert_eq!(
        count(&world, "POST /volumes/create"),
        1,
        "the call made no home of its own"
    );
    assert_eq!(
        containers(&world, "wp/prepare:test"),
        2,
        "the sign-in was put in the one it had"
    );
    over(device).await;
    assert!(world.engine.volumes().is_empty(), "the home goes with its call");
    over(connected(&world).await).await;
    assert_eq!(
        count(&world, "POST /volumes/create"),
        2,
        "nothing is shared between calls"
    );
    assert_eq!(world.turns.opened().len(), 2, "each call has a tools token of its own");
}

#[tokio::test]
async fn a_call_that_comes_while_its_home_is_being_made_waits_for_it() {
    let world = world().await;
    world.link().await;
    world.engine.slow_to_create(Duration::from_millis(100));
    for _ in 0..3 {
        agent(&world).await.stand_by("ann");
    }
    over(connected(&world).await).await;
    assert_eq!(count(&world, "POST /volumes/create"), 1, "one home a reader");
}

#[tokio::test]
async fn a_home_nobody_uses_is_cleared() {
    let world = forgetful(Duration::from_millis(100)).await;
    world.link().await;
    readied(&world).await;
    until("it is cleared", || world.engine.volumes().is_empty()).await;
    over(connected(&world).await).await;
    assert_eq!(count(&world, "POST /volumes/create"), 2);
}

#[tokio::test]
async fn nothing_is_made_for_a_reader_who_cannot_call() {
    let world = world().await;
    agent(&world).await.stand_by("ann");
    quiet(&world).await;
    world.link().await;
    agent(&world).await.stand_by("bob");
    quiet(&world).await;
    run(
        &world.store,
        "UPDATE server_setting SET value='false' WHERE name='ai.codex_voice'",
    );
    agent(&world).await.stand_by("ann");
    quiet(&world).await;
}

#[tokio::test]
async fn signing_out_takes_a_waiting_home_with_it() {
    let world = world().await;
    world.link().await;
    readied(&world).await;
    let began = Instant::now();
    world.provider.disconnect("ann").await.unwrap();
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "it doesn't wait for the home to expire"
    );
    assert_eq!(world.engine.volumes(), Vec::<String>::new());
}

#[tokio::test]
async fn a_home_that_cannot_be_filled_is_replaced() {
    let world = world().await;
    world.link().await;
    readied(&world).await;
    world.engine.queue(&id("wp/prepare:test"), Transcript::new(1));
    over(connected(&world).await).await;
    assert_eq!(count(&world, "POST /volumes/create"), 2);
    assert_eq!(world.engine.containers(), 0, "the container that waited for it is gone");
}

async fn chat_readied(world: &World) {
    world.provider.stand_by("ann");
    until("a home is made", || {
        containers(world, "wp/prepare:test") > 0 && world.engine.containers() == 0
    })
    .await;
}

#[tokio::test]
async fn an_open_chat_and_a_call_share_the_one_home_that_waits() {
    let world = world().await;
    world.link().await;
    chat_readied(&world).await;
    agent(&world).await.stand_by("ann");
    world.provider.stand_by("ann");
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(count(&world, "POST /volumes/create"), 1);
    assert_eq!(containers(&world, "wp/codex:test"), 0, "the program hasn't started");
    assert!(world.engine.inputs().is_empty(), "the sign-in isn't in it");
    assert!(world.turns.opened().is_empty(), "no tools token was given out");
    over(connected(&world).await).await;
    assert_eq!(count(&world, "POST /volumes/create"), 1, "the call took it");
}

#[tokio::test]
async fn a_chat_is_readied_where_calls_are_off_and_never_for_a_reader_who_is_signed_out() {
    let world = world().await;
    world.provider.stand_by("ann");
    quiet(&world).await;
    world.link().await;
    world.provider.stand_by("bob");
    quiet(&world).await;
    run(
        &world.store,
        "UPDATE server_setting SET value='false' WHERE name='ai.codex_voice'",
    );
    chat_readied(&world).await;
    assert_eq!(world.engine.volumes().len(), 1);
    world.provider.disconnect("ann").await.unwrap();
    assert_eq!(world.engine.volumes(), Vec::<String>::new());
}
