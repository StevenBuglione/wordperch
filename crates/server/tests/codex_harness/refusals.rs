use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::providers::routes;
use wordperch_intelligence::tasks::store::Tasks;

use super::super::support::why::{everyday_turn, why};
use super::super::*;

#[tokio::test]
async fn the_everyday_record_says_why_codex_was_stopped_and_never_what_it_sent() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    world
        .store
        .write(|tx| {
            tx.execute("INSERT INTO library_series(id) VALUES('b1')", [])
                .map_err(wordperch_store::Error::from)
        })
        .unwrap();
    let provider = world.provider(quick());
    let readers = ReaderProviders::new(Arc::new(provider.clone())).operator(Arc::new(|r| r == "ann"));
    let route = routes::codex(support::store::entry("codex", readers), &provider);
    let tasks = Tasks::new(Arc::clone(&world.store));
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    for (frame, reason, form) in [
        (
            json!({"type": "item.completed", "item": {"id": "i9", "type": "tool_call", "text": PASSAGE}}),
            Some("not_a_reply"),
            Some("item.completed/tool_call"),
        ),
        (
            json!({"type": "Elinor walked to the harbour", "item": {"id": "i9", "type": PASSAGE}}),
            Some("unexpected_event"),
            Some("unnamed/unnamed"),
        ),
    ] {
        let whole = events(&grounded());
        let mut lines: Vec<String> = whole.lines().map(str::to_owned).collect();
        lines.insert(2, frame.to_string());
        let transcript = Transcript::new(0).input().stdout(&(lines.join("\n") + "\n"));
        world.engine.queue(&world.image, transcript);
        let mut call = support::store::call(&route, "explain", 0);
        call.operation = None;
        let request = support::store::study_explain(&[PASSAGE]);
        let ended = gate::run_task::<Domains>(&gated, &route, call, request, false).await;
        assert!(ended.is_err(), "{ended:?}");
        let turn = everyday_turn();
        let told = why(&turn);
        assert_eq!(told[..3], [Some("codex_failed"), reason, form]);
        assert_eq!(told[3], Some("wordperch-codex"));
        assert!(told[4].is_some() && told[5].is_some(), "{turn:?}");
        assert!(!format!("{turn:?}").contains("Elinor"));
    }
}
