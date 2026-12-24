use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_providers::routes;
use wordperch_store::Store;

use super::super::support::why::{Turn, everyday_turn, why};
use super::super::*;

pub(super) fn with(frame: &Value) -> String {
    let whole = events("claude-haiku-4-5", &grounded());
    let mut lines: Vec<String> = whole.lines().map(str::to_owned).collect();
    lines.insert(2, frame.to_string());
    lines.join("\n") + "\n"
}

pub(super) async fn ran(printed: &str) -> (bool, Arc<Store>) {
    let world = world().await;
    world.volume("ann").await;
    world.status(true, "claude.ai");
    let transcript = Transcript::new(0).input().stdout(printed);
    world.engine.queue(&world.image, transcript);
    let (_dir, store) = support::store::store();
    let tasks = Tasks::new(Arc::clone(&store));
    let provider = world.provider();
    let readers = ReaderProviders::new(Arc::new(provider.clone()));
    let route = routes::claude(support::store::entry("claude", readers), &provider);
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    let call = support::store::call(&route, "explain", 0);
    let request = support::store::study_explain(&[PASSAGE]);
    let ended = gate::run_task::<Domains>(&gated, &route, call, request, false).await;
    (ended.is_ok(), store)
}

async fn stopped(printed: &str) -> Turn {
    assert!(!ran(printed).await.0);
    everyday_turn()
}

#[tokio::test]
async fn the_everyday_record_says_why_claude_was_stopped_and_never_what_it_sent() {
    let frame = json!({"type": "user", "session_id": "s-5eedc000",
        "message": {"role": "user", "content": [{"type": "text", "text": PASSAGE}]}});
    let turn = stopped(&with(&frame)).await;
    assert_eq!(
        why(&turn),
        [
            Some("claude_failed"),
            Some("unknown_form"),
            Some("user/text"),
            Some("wordperch-claude"),
            Some("1.1.3"),
            Some(VERSION),
        ]
    );
    assert_eq!(turn.get("wordperch.ai.setting"), None);
    assert!(!format!("{turn:?}").contains("Elinor"));
}

#[tokio::test]
async fn the_everyday_record_names_the_setting_claude_started_with_open() {
    let whole = events("claude-haiku-4-5", &grounded());
    let printed: Vec<String> = whole
        .lines()
        .map(|line| {
            let mut event: Value = serde_json::from_str(line).unwrap();
            if event["subtype"] == "init" {
                event["skills"] = json!([PASSAGE]);
            }
            event.to_string()
        })
        .collect();
    let turn = stopped(&(printed.join("\n") + "\n")).await;
    assert_eq!(why(&turn)[1..3], [Some("open"), Some("system/init")]);
    assert_eq!(turn.get("wordperch.ai.setting").map(String::as_str), Some("skills"));
    assert!(!format!("{turn:?}").contains("Elinor"));
}
