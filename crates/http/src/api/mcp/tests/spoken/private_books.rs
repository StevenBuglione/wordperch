use std::sync::atomic::AtomicBool;

use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::voice::session::{Backing, Question};
use wordperch_providers_api::task::Aloud;

use super::super::private_books::{hide, library, tells_nothing};
use super::remembering::{Heard, put};
use super::*;
use crate::api::ai::space::tests::script::{Step, say};
use crate::api::ai::space::tests::world::{ANN, OTHER_BOOK, World as Space};
use crate::api::voice::chat::Picks;
use crate::api::voice::helper::{About as Asking, helper};

const TELLS: &str = "Riverside Tales by Jory Fenn is next, the one with Zyra.";

#[tokio::test]
async fn a_talk_starts_without_what_was_said_of_a_book_that_is_private_now() {
    let world = library();
    let thread = world.chat(ANN).await;
    let learned = json!({"text": "Compares it with Riverside Tales by Jory Fenn.", "kind": "view"});
    let steps = || {
        vec![
            Step::Call("search_library", json!({})),
            Step::Call("remember", learned.clone()),
            say(&[TELLS]),
        ]
    };
    world.ask(ANN, &thread, "What next?", steps()).await;
    let elsewhere = world.chat(ANN).await;
    world.ask(ANN, &elsewhere, "What after that?", steps()).await;
    let started = Box::pin(Spoken::saving(world, Some(&thread))).await;
    let heard = format!("{:?} {}", started.talk.earlier, started.talk.work);
    assert!(heard.contains(TELLS) && heard.contains("Compares it"), "{heard}");

    let world = Box::pin(started.ends()).await;
    tokio::time::sleep(Duration::from_millis(5)).await;
    hide(&world, OTHER_BOOK);
    let started = Box::pin(Spoken::saving(world, Some(&thread))).await;
    let talk = &started.talk;
    let heard = format!("{:?} {} {}", talk.earlier, talk.work, talk.context);
    tells_nothing("the start of a talk", &heard);
    assert!(heard.contains("What next?"), "their own words stay: {heard}");
    let found = started.calls("search_library", &json!({})).await.unwrap();
    tells_nothing("a talk's search", &found.to_string());
}

async fn answered(world: &Space, desk: &Arc<dyn Backing>, tools: Arc<Heard>, text: &str, steps: Vec<Step>) -> String {
    world.script.steps.lock().unwrap().extend(steps);
    let answer = desk.ask(Question {
        id: wordperch_store::uuid().unwrap(),
        text: text.to_owned(),
        aloud: Aloud {
            guide: "Answer aloud.".into(),
            tools,
        },
        over: Arc::new(AtomicBool::new(false)),
    });
    answer.await.unwrap()
}

#[tokio::test]
async fn a_running_talk_forgets_a_book_as_soon_as_it_is_private() {
    for saves in [true, false] {
        let world = library();
        let thread = world.chat(ANN).await;
        let about = Asking {
            book: Some(LANTERN.into()),
            thread: Some(thread.clone()),
            saves,
        };
        let picks = Picks {
            recent: vec![ModelChoice::account("account:small")],
            ..Picks::default()
        };
        let desk = Box::pin(helper(&world.api, &"A".repeat(43).into(), about, picks, &[]))
            .await
            .unwrap();
        let last = || world.script.asked.lock().unwrap().last().cloned().unwrap().whole;
        let steps = vec![Step::Call("search_library", json!({})), say(&[TELLS])];
        let tools = put(&world, &thread, "q1", "What next?");
        assert_eq!(answered(&world, &desk, tools, "What next?", steps).await, TELLS);
        let tools = put(&world, &thread, "q2", "Go on.");
        answered(&world, &desk, tools, "Go on.", Vec::new()).await;
        assert!(saves || last().contains("Riverside"), "{}", last());

        hide(&world, OTHER_BOOK);
        let tools = put(&world, &thread, "q3", "And then?");
        answered(&world, &desk, tools, "And then?", Vec::new()).await;
        tells_nothing("a running talk", &last());
        assert!(last().contains("What next?"), "their own words stay: {}", last());
    }
}
