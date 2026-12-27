use super::super::*;
use super::kept_check::{Asking, asked, login};

const A_LOOKS_LIMIT: Duration = Duration::from_mins(10);

async fn opened() -> Asking {
    let world = world().await;
    let times = Times {
        early: A_LOOKS_LIMIT,
        ..quick()
    };
    let provider = ClaudeProvider::new(world.hosting.clone(), times);
    world.volume("ann").await;
    Asking { world, provider }
}

impl Asking {
    async fn looked(&self, times: usize) {
        for _ in 0..6_000 {
            if self.starts().len() == times && self.world.engine.containers() == 0 {
                return self.stays_quiet(times).await;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(self.starts().len(), times, "the early look is over");
    }

    async fn stays_quiet(&self, times: usize) {
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(self.starts().len(), times);
        assert_eq!(self.world.engine.containers(), 0);
    }
}

#[tokio::test]
async fn an_open_chat_has_its_account_looked_at_without_any_way_out() {
    let asking = opened().await;
    asking.world.status(true, "claude.ai");
    asking.provider.stand_by("ann");
    asking.looked(1).await;
    let looks = asking.world.claude_runs();
    assert_eq!(asking.starts(), ["auth"]);
    assert_eq!(looks[0]["HostConfig"]["NetworkMode"], "none");
    assert!(!looks[0].to_string().contains("10.89.0.2"), "{}", looks[0]);
    asking.answers();
    asking.provider.run(asked("ann")).await.unwrap();
    assert_eq!(asking.starts(), ["auth", "--print"], "the question starts at once");
}

#[tokio::test]
async fn a_reader_has_one_look_at_a_time_and_none_while_the_last_one_counts() {
    let asking = opened().await;
    asking.world.engine.slow_to_create(Duration::from_millis(100));
    asking.world.status(true, "claude.ai");
    for _ in 0..5 {
        asking.provider.stand_by("ann");
    }
    asking.looked(1).await;
    asking.stays_quiet(1).await;
    asking.provider.stand_by("ann");
    asking.stays_quiet(1).await;
}

#[tokio::test]
async fn a_question_never_waits_for_a_look_that_is_still_running() {
    let asking = opened().await;
    let slow = Transcript::new(0).held();
    asking.world.engine.queue(&asking.world.image, slow);
    asking.provider.stand_by("ann");
    while asking.starts().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    asking.world.status(true, "claude.ai");
    asking.answers();
    let answer = tokio::time::timeout(A_LOOKS_LIMIT / 2, asking.provider.run(asked("ann")));
    answer.await.expect("the question didn't wait").unwrap();
    assert_eq!(
        asking.starts(),
        ["auth", "auth", "--print"],
        "it started as it always has"
    );
    asking.looked(3).await;
    asking.answers();
    asking.provider.run(asked("ann")).await.unwrap();
    assert_eq!(asking.starts().len(), 4, "the question's own check is kept");
}

#[tokio::test]
async fn a_look_whose_container_is_still_being_made_is_dropped_too() {
    let asking = opened().await;
    asking.world.engine.hold_next_container();
    asking.provider.stand_by("ann");
    while !asking.world.engine.holding() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    asking.world.status(true, "claude.ai");
    asking.answers();
    asking.provider.run(asked("ann")).await.unwrap();
    assert_eq!(asking.starts(), ["auth", "auth", "--print"]);
    asking.world.status(true, "claude.ai");
    asking.world.engine.let_go();
    asking.looked(3).await;
}

#[tokio::test]
async fn an_early_look_that_finds_no_plan_decides_nothing() {
    for (logged_in, method) in [(false, "none"), (true, "console")] {
        let asking = opened().await;
        asking.world.status(logged_in, method);
        asking.provider.stand_by("ann");
        asking.looked(1).await;
        asking.world.status(true, "claude.ai");
        asking.answers();
        asking.provider.run(asked("ann")).await.unwrap();
        assert_eq!(asking.starts(), ["auth", "auth", "--print"]);
    }
}

#[tokio::test]
async fn nothing_starts_for_a_reader_who_never_signed_in() {
    let asking = opened().await;
    asking.provider.stand_by("ben");
    asking.stays_quiet(0).await;
}

#[tokio::test]
async fn an_early_look_never_outlives_a_change_of_account() {
    let asking = opened().await;
    asking.world.status(true, "claude.ai");
    asking.provider.stand_by("ann");
    asking.looked(1).await;
    asking.world.engine.queue(&asking.world.image, login().held());
    let sign_in = asking.provider.begin_sign_in("ann").await.unwrap();
    sign_in.cancel();
    drop(sign_in);
    asking.is_checked_again_and_finds_another_payer().await;
}
