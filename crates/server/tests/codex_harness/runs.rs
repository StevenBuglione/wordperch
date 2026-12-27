use std::time::Duration;

use wordperch_providers_api::AccountProvider as _;
use wordperch_testkit::engine::Transcript;

use crate::{World, auth, events, explain, grounded, quick, world};

impl World {
    fn recorded(&self) -> Vec<(String, String)> {
        let runs = self.runs.last("codex").into_iter();
        runs.map(|run| (run.kind, run.outcome)).collect()
    }

    async fn ended(&self) -> Vec<(String, String)> {
        for _ in 0..200 {
            if self.recorded().iter().all(|(_, outcome)| outcome != "running") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.recorded()
    }
}

fn explained(outcome: &str) -> (String, String) {
    ("explain".to_owned(), outcome.to_owned())
}

#[tokio::test]
async fn an_answered_and_a_failed_run_are_both_among_the_last_runs() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let answer = Transcript::new(0).input().stdout(&events(&grounded()));
    world.engine.queue(&world.image, answer);
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.ended().await, [explained("completed")]);

    world.engine.queue(&world.image, Transcript::new(3).input());
    provider.run(explain("ann")).await.unwrap_err();
    assert_eq!(world.ended().await, [explained("failed"), explained("completed")]);
}

#[tokio::test]
async fn a_dropped_run_is_recorded_as_stopped() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    world.engine.queue(&world.image, Transcript::new(0).input().held());
    let run = provider.run(explain("ann"));
    let stopped = tokio::time::timeout(Duration::from_millis(500), run).await;
    assert!(stopped.is_err(), "the explain was still running");
    assert_eq!(world.ended().await, [explained("stopped")]);
}
