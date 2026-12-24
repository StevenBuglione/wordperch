use serde_json::{Value, json};
use wordperch_signals::hub;

use super::private_books::{Agent, hide, library};
use super::shelves::{SHELF, shelve};
use crate::api::ai::space::tests::world::{ANN, BOOK, OTHER_BOOK, World as Space};
use crate::api::diagnostics::tests::everything_kept;

async fn kept(world: &Space) -> (Vec<Value>, String) {
    let (file, disk) = everything_kept(&world.api, ANN).await;
    let lines = file.lines().map(|line| serde_json::from_str::<Value>(line).unwrap());
    let calls = lines.filter(|line| line["event"] == "agent_tool").collect();
    (calls, file + &disk)
}

fn without_its_time(call: &Value) -> Value {
    let mut call = call.clone();
    for own in ["time_ms", "duration_ms", "trace_id", "span_id", "parent_span_id"] {
        call.as_object_mut().unwrap().remove(own);
    }
    call
}

#[tokio::test]
async fn an_agents_calls_are_recorded_by_tool_and_result_alone() {
    hub::develop([(ANN.to_owned(), i64::MAX)]);
    let world = library();
    shelve(&world, ANN, SHELF, &[BOOK]);
    let agent = Agent::named(&world, ANN, "Lamp keeper", true);
    let calls = [
        ("list_shelves", json!({})),
        ("get_shelf", json!({"shelf_id": SHELF})),
        ("create_collection", json!({"name": "Winter evenings"})),
        ("add_to_collection", json!({"shelf_id": SHELF, "book_id": OTHER_BOOK})),
        (
            "remove_from_collection",
            json!({"shelf_id": SHELF, "book_id": OTHER_BOOK}),
        ),
        ("start_study_session", json!({"book_id": BOOK})),
    ];
    for (tool, arguments) in &calls {
        let told = agent.calls(tool, arguments).await;
        assert_eq!(told["isError"], false, "{tool}: {told}");
    }
    let (kept, all) = kept(&world).await;
    let tools: Vec<_> = kept
        .iter()
        .map(|call| call["attributes"]["gen_ai.tool.name"].as_str().unwrap())
        .collect();
    assert_eq!(tools, calls.map(|(tool, _)| tool));
    for call in &kept {
        assert_eq!(call["level"], "everyday");
        assert_eq!(call["attributes"]["wordperch.outcome"], "done");
        assert_eq!(call["attributes"].as_object().unwrap().len(), 3, "{call}");
    }
    for words in [
        "Lamps",
        "Winter evenings",
        "Lamp keeper",
        SHELF,
        BOOK,
        OTHER_BOOK,
        "Lantern",
        "Riverside",
    ] {
        assert!(!all.contains(words), "{words:?} was recorded");
    }
}

async fn ask_for_books_that_arent_there(agent: &Agent<'_>) {
    for (tool, more) in [
        ("get_book", json!({})),
        ("get_reading_position", json!({})),
        ("start_study_session", json!({})),
        ("recap", json!({})),
        ("add_to_collection", json!({"shelf_id": SHELF})),
        ("add_bookmark", json!({"quote": "Zyra walked past"})),
    ] {
        for book in [OTHER_BOOK, "no-such-book"] {
            let mut arguments = more.clone();
            arguments["book_id"] = json!(book);
            let told = agent.calls(tool, &arguments).await;
            assert_eq!(told["isError"], true, "{tool}: {told}");
        }
    }
}

#[tokio::test]
async fn an_agent_asking_for_a_private_book_is_recorded_as_asking_for_none() {
    for develops in [false, true] {
        hub::develop(develops.then(|| (ANN.to_owned(), i64::MAX)));
        let world = library();
        shelve(&world, ANN, SHELF, &[BOOK, OTHER_BOOK]);
        hide(&world, OTHER_BOOK);
        ask_for_books_that_arent_there(&Agent::new(&world)).await;
        let (kept, all) = kept(&world).await;
        assert_eq!(kept.len(), 12, "{kept:#?}");
        for pair in kept.chunks(2) {
            assert_eq!(without_its_time(&pair[0]), without_its_time(&pair[1]));
            assert_eq!(pair[0]["attributes"]["error.type"], "book_not_found", "{}", pair[0]);
        }
        for words in ["private", OTHER_BOOK, "no-such-book", "Riverside", "Zyra"] {
            assert!(!all.contains(words), "{words:?} was recorded");
        }
    }
}
