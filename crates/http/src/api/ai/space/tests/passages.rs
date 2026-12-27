use serde_json::json;

use super::script::{Step, say};
use super::world::{ANN, BOOK, World, first_text};

const HERE: i32 = 1_000;

fn unread() -> Vec<String> {
    let [_, (_, here), (_, later)] = first_text();
    let mut start = 0;
    let mut lines: Vec<String> = Vec::new();
    for line in here.split("\n\n") {
        if start >= HERE {
            lines.push(line.to_owned());
        }
        start += i32::try_from(line.len()).unwrap() + 2;
    }
    lines.extend(later.split("\n\n").map(str::to_owned));
    lines
}

fn holds_unread(told: &str) -> Option<String> {
    unread().into_iter().find(|line| told.contains(line.as_str()))
}

#[tokio::test]
async fn a_question_from_a_passage_stays_within_the_pages_read() {
    assert!(unread().len() > 100);
    for kind in ["selection", "quote", "note"] {
        for question in ["Explain this passage", "Who is Corvane, and how does it end?"] {
            let world = World::new();
            world.read(ANN, "e1", "one", i32::try_from(first_text()[0].1.len()).unwrap());
            world.read(ANN, "e1", "two", HERE);
            let thread = world.chat(ANN).await;
            let quote = "Gate 3: today Jory Vale rang the ferry bell 3 times.";
            let context = json!([{"kind": kind, "label": "Page", "book": BOOK, "quote": quote}]);
            let steps = vec![
                Step::Call("get_chapter", json!({"chapter": 2})),
                Step::Call("get_chapter", json!({"chapter": 3})),
                Step::Call("search_book", json!({"query": "Corvane"})),
                Step::Call("search_book", json!({"query": "ferry bell"})),
                Step::Call("recap", json!({})),
                say(&["He rang the bell."]),
            ];
            world.ask_with(ANN, &thread, question, context, steps).await;
            let sent = world.script.asked.lock().unwrap().last().unwrap().whole.clone();
            assert!(sent.contains(quote), "the passage goes with the question: {sent}");
            assert_eq!(holds_unread(&sent), None, "sent with the question: {sent}");
            let told = world.script.told.lock().unwrap().clone();
            assert_eq!(told.len(), 5);
            assert!(told[0].to_string().contains("Gate 3:"), "{}", told[0]);
            let told: String = told.iter().map(ToString::to_string).collect();
            assert_eq!(holds_unread(&told), None, "{told}");
            assert!(!told.contains("Mara lost"), "{told}");
        }
    }
}

#[tokio::test]
async fn the_same_question_reaches_the_rest_once_it_is_read() {
    let world = World::new();
    for (chapter, (_, text)) in ["one", "two", "three"].into_iter().zip(first_text()) {
        world.read(ANN, "e1", chapter, i32::try_from(text.len()).unwrap());
    }
    let thread = world.chat(ANN).await;
    let context = json!([{"kind": "selection", "label": "Page", "book": BOOK, "quote": "Gate 3: today Jory Vale"}]);
    let steps = vec![
        Step::Call("get_chapter", json!({"chapter": 3})),
        Step::Call("search_book", json!({"query": "Corvane"})),
        say(&["He rang the bell."]),
    ];
    world.ask_with(ANN, &thread, "Who is Corvane?", context, steps).await;
    for told in world.script.told.lock().unwrap().iter() {
        assert!(told.to_string().contains("Mara lost"), "{told}");
    }
}
