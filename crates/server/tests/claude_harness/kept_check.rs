use std::sync::atomic::{AtomicBool, Ordering};

use wordperch_harness_api::{Harnesses, Loaded, Pending};

use super::super::*;

pub(super) fn asked(reader: &str) -> TaskRequest {
    TaskRequest::new(reader, "explain", vec![PASSAGE.to_owned()])
}

pub(super) struct Asking {
    pub(super) world: World,
    pub(super) provider: ClaudeProvider,
}

impl Asking {
    async fn answered_once() -> Self {
        Self::on(world().await).await
    }

    async fn on(world: World) -> Self {
        let provider = world.provider();
        world.volume("ann").await;
        let asking = Self { world, provider };
        asking.world.status(true, "claude.ai");
        asking.answers();
        asking.provider.run(asked("ann")).await.unwrap();
        assert_eq!(asking.starts(), ["auth", "--print"]);
        asking
    }

    pub(super) fn answers(&self) {
        let told = events("claude-haiku-4-5", &grounded());
        let answer = Transcript::new(0).input().stdout(&told);
        self.world.engine.queue(&self.world.image, answer);
    }

    fn fails(&self) {
        let nothing = Transcript::new(1).input();
        self.world.engine.queue(&self.world.image, nothing);
    }

    pub(super) fn starts(&self) -> Vec<String> {
        let first = |run: &Value| {
            let words = run["Cmd"].as_array().unwrap();
            let known = |word: &&Value| ["auth", "--print"].iter().any(|known| *word == known);
            words.iter().find(known).unwrap().as_str().unwrap().to_owned()
        };
        self.world.claude_runs().iter().map(first).collect()
    }

    fn since(&self, before: usize) -> Vec<String> {
        self.starts().split_off(before)
    }

    pub(super) async fn is_checked_again_and_finds_another_payer(&self) {
        let before = self.starts().len();
        self.world.status(true, "console");
        self.answers();
        let refused = self.provider.run(asked("ann")).await.unwrap_err();
        assert_eq!(refused.problem, Problem::Account);
        assert_eq!(self.since(before), ["auth"], "nothing was asked on the other account");
    }
}

#[tokio::test]
async fn the_next_question_needs_no_second_look_at_the_account() {
    let asking = Asking::answered_once().await;
    asking.answers();
    asking.provider.run(asked("ann")).await.unwrap();
    assert_eq!(asking.starts(), ["auth", "--print", "--print"]);
}

#[tokio::test]
async fn a_look_from_the_settings_page_serves_the_next_question_and_is_always_taken() {
    let asking = Asking::answered_once().await;
    asking.world.status(true, "claude.ai");
    assert_eq!(asking.provider.status("ann").await, Ok(AccountStatus::Connected));
    asking.answers();
    asking.provider.run(asked("ann")).await.unwrap();
    assert_eq!(asking.starts(), ["auth", "--print", "auth", "--print"]);
    asking.world.status(true, "console");
    assert_eq!(asking.provider.status("ann").await, Ok(AccountStatus::OtherAccount));
    asking.is_checked_again_and_finds_another_payer().await;
}

#[tokio::test]
async fn one_readers_account_says_nothing_about_anothers() {
    let asking = Asking::answered_once().await;
    asking.world.volume("ben").await;
    asking.world.status(true, "console");
    let refused = asking.provider.run(asked("ben")).await.unwrap_err();
    assert_eq!(refused.problem, Problem::Account);
}

#[tokio::test]
async fn an_unfinished_sign_out_is_followed_by_a_new_look() {
    let asking = Asking::answered_once().await;
    asking.world.engine.queue(&asking.world.image, Transcript::new(0));
    asking.world.status(true, "claude.ai");
    assert_eq!(asking.provider.disconnect("ann").await, Ok(Disconnection::Unconfirmed));
    asking.is_checked_again_and_finds_another_payer().await;
}

#[tokio::test]
async fn a_finished_sign_out_leaves_nothing_to_ask_with() {
    let asking = Asking::answered_once().await;
    asking.world.engine.queue(&asking.world.image, Transcript::new(0));
    asking.world.status(false, "none");
    assert_eq!(asking.provider.disconnect("ann").await, Ok(Disconnection::Removed));
    let before = asking.starts().len();
    let refused = asking.provider.run(asked("ann")).await.unwrap_err();
    assert_eq!(refused.problem, Problem::SignedOut);
    assert_eq!(asking.since(before), Vec::<String>::new());
    asking.world.volume("ann").await;
    asking.is_checked_again_and_finds_another_payer().await;
}

pub(super) fn login() -> Transcript {
    Transcript::new(0).stdout(&format!("visit: {URL}\n")).input()
}

#[tokio::test]
async fn the_look_never_outlives_a_change_of_account() {
    let asking = Asking::answered_once().await;
    asking.world.engine.queue(&asking.world.image, login());
    let sign_in = asking.provider.begin_sign_in("ann").await.unwrap();
    asking.world.status(true, "claude.ai");
    asking.answers();
    asking.provider.run(asked("ann")).await.unwrap();
    assert_eq!(
        asking.since(2),
        ["auth", "auth", "--print"],
        "a sign-in is open, so the account is looked at"
    );
    let code = sign_in.prepare(&code()).unwrap();
    asking.world.status(true, "claude.ai");
    assert_eq!(sign_in.submit(code).await, Ok(AccountStatus::Connected));
    drop(sign_in);
    let renewed = asking.starts().len();
    asking.world.status(true, "claude.ai");
    assert_eq!(asking.provider.status("ann").await, Ok(AccountStatus::Connected));
    assert_eq!(asking.since(renewed), ["auth"]);
}

#[tokio::test]
async fn a_sign_in_that_began_and_was_given_up_is_followed_by_a_new_look() {
    let asking = Asking::answered_once().await;
    asking.world.engine.queue(&asking.world.image, login().held());
    let sign_in = asking.provider.begin_sign_in("ann").await.unwrap();
    sign_in.cancel();
    drop(sign_in);
    asking.is_checked_again_and_finds_another_payer().await;
}

#[tokio::test]
async fn an_error_on_a_kept_look_is_explained_by_a_new_one_and_nothing_is_asked_twice() {
    for (logged_in, method, problem) in [
        (true, "claude.ai", Problem::Failed),
        (true, "console", Problem::Account),
        (false, "none", Problem::SignedOut),
    ] {
        let asking = Asking::answered_once().await;
        asking.fails();
        asking.world.status(logged_in, method);
        let refused = asking.provider.run(asked("ann")).await.unwrap_err();
        assert_eq!(refused.problem, problem);
        assert_eq!(asking.starts(), ["auth", "--print", "--print", "auth"]);
    }
}

#[tokio::test]
async fn an_error_right_after_a_look_is_followed_by_a_new_look() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    let asking = Asking { world, provider };
    asking.world.status(true, "claude.ai");
    asking.fails();
    asking.provider.run(asked("ann")).await.unwrap_err();
    assert_eq!(asking.starts(), ["auth", "--print"]);
    asking.is_checked_again_and_finds_another_payer().await;
}

#[tokio::test]
async fn a_restart_begins_with_a_new_look() {
    let mut asking = Asking::answered_once().await;
    asking.provider = asking.world.provider();
    asking.is_checked_again_and_finds_another_payer().await;
}

struct Updated {
    before: Arc<dyn Harnesses>,
    after: Arc<dyn Harnesses>,
    done: AtomicBool,
}

impl std::fmt::Debug for Updated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Updated")
    }
}

impl Harnesses for Updated {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        if self.done.load(Ordering::SeqCst) {
            self.after.find(program)
        } else {
            self.before.find(program)
        }
    }
}

#[tokio::test]
async fn an_updated_plugin_looks_at_the_account_itself() {
    let mut world = world().await;
    let plugins = Arc::new(Updated {
        before: support::shelf::harnesses(),
        after: support::shelf::harnesses(),
        done: AtomicBool::new(false),
    });
    world.hosting.harnesses = Arc::<Updated>::clone(&plugins);
    let asking = Asking::on(world).await;
    plugins.done.store(true, Ordering::SeqCst);
    asking.is_checked_again_and_finds_another_payer().await;
}
