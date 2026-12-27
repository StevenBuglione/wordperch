use serde_json::{Value, json};

use super::script::{Step, keep, say};
use super::world::{ANN, BOOK, World, first_text, lines};
use crate::{Services, Tested};
use wordperch_intelligence_api::spaces::{Fence, Sight, SpacesCalls as _};

const LATE: &str = "Thinks Corvane stole the lantern.";

async fn asked_at_the_end(world: &World) -> String {
    world.read(ANN, "e1", "one", 4_000);
    world.read(ANN, "e1", "two", 3_000);
    world.read(ANN, "e1", "three", 1_500);
    let thread = world.chat(ANN).await;
    let steps = vec![keep(LATE), say(&["Corvane has the lantern."])];
    world.ask(ANN, &thread, "Did Corvane steal the lantern?", steps).await;
    thread
}

async fn sees_nothing_late(world: &World) {
    let page = world.space(ANN).await;
    assert!(!page.to_string().contains("Corvane"), "{page}");
    assert_eq!(page["laterKnown"], 1);
    let list = world.get(ANN, "me/ai/threads").await;
    assert!(!list.to_string().contains("Corvane"), "{list}");
    let thread = world.chat(ANN).await;
    let steps = vec![
        Step::Call("list_chats", json!({})),
        Step::Call("search_chats", json!({"query": "Corvane"})),
    ];
    world.ask(ANN, &thread, "Where was I?", steps).await;
    assert!(
        !world.known().unwrap_or_default().contains("Corvane"),
        "{:?}",
        world.known()
    );
    for told in world.script.told.lock().unwrap().iter() {
        assert_eq!(
            told["chats"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c.to_string().contains("Corvane"))
                .count(),
            0
        );
    }
    let found = world.get(ANN, "me/ai/threads?q=Corvane").await;
    assert_eq!(found["threads"], json!([]));
}

#[tokio::test]
async fn a_reader_who_moves_back_is_shown_nothing_from_further_on() {
    let world = World::new();
    let late = asked_at_the_end(&world).await;
    assert_eq!(world.space(ANN).await["known"][0]["text"], LATE);
    world.open_at(ANN, "e1", "one", 100);
    sees_nothing_late(&world).await;
    let list = world.get(ANN, "me/ai/threads").await;
    let hidden = list["threads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|thread| thread["id"] == late)
        .unwrap();
    assert_eq!(hidden["later"], true);
    assert!(
        !hidden["title"].as_str().unwrap().is_empty(),
        "installed apps can't read a chat without a title"
    );
    let page = world.space(ANN).await;
    assert_eq!((&page["known"], &page["laterChats"]), (&json!([]), &json!(1)));
    assert_eq!(
        page["chats"][0]["title"], "Where was I?",
        "what the reader asks here stays in sight"
    );
    assert!(
        !page.to_string().contains("As you like"),
        "its answer drew on all that was read: {page}"
    );
    world.open_at(ANN, "e1", "three", 1_500);
    let page = world.space(ANN).await;
    assert_eq!(
        (&page["known"][0]["text"], &page["laterChats"]),
        (&json!(LATE), &json!(0))
    );
}

#[tokio::test]
async fn an_answer_is_as_late_as_what_the_reader_had_read_when_it_was_written() {
    let world = World::new();
    asked_at_the_end(&world).await;
    world.open_at(ANN, "e1", "one", 100);
    let thread = world.chat(ANN).await;
    world
        .ask(
            ANN,
            &thread,
            "Tell me about the road?",
            vec![keep("Likes the stone road best."), say(&["Gladly."])],
        )
        .await;
    assert_eq!(world.last_told()["kept"], true);
    let page = world.space(ANN).await;
    assert_eq!(
        (&page["known"], &page["laterKnown"]),
        (&json!([]), &json!(2)),
        "the model could see all that was read"
    );
}

#[tokio::test]
async fn a_new_edition_keeps_the_places_it_can_match_and_leaves_out_the_rest() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    let early = world.chat(ANN).await;
    let steps = vec![keep("Likes the stone road best."), say(&["The road is old."])];
    world.ask(ANN, &early, "How old is the road?", steps).await;
    asked_at_the_end(&world).await;
    let mut sections = first_text();
    sections[0].1 = format!("A new foreword about this edition.\n\n{}", sections[0].1);
    sections[2].1 = lines("Page #: nothing here is as it was before.", 80);
    world.edition("e1b", BOOK, &sections);
    world.open_at(ANN, "e1b", "one", 1_600);
    let page = world.space(ANN).await;
    let texts: Vec<&Value> = page["known"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["text"])
        .collect();
    assert_eq!(texts, ["Likes the stone road best."], "{page}");
    assert_eq!((&page["chatCount"], &page["laterChats"]), (&json!(1), &json!(1)));
    sees_nothing_late(&world).await;
    world.open_at(ANN, "e1b", "three", 3_000);
    let page = world.space(ANN).await;
    assert!(
        !page.to_string().contains("Corvane"),
        "an unmatched place stays out: {page}"
    );
    world.open_at(ANN, "e1b", "one", 40);
    assert_eq!(
        world.space(ANN).await["known"],
        json!([]),
        "a matched place still counts"
    );
}

#[tokio::test]
async fn an_older_chat_is_as_late_as_everything_read_so_far() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    world.read(ANN, "e1", "two", 1_000);
    world.old_chat(ANN, "old", "Who rang the bell?", "Jory did.");
    assert_eq!(world.space(ANN).await["chats"][0]["title"], "Who rang the bell?");
    world.open_at(ANN, "e1", "one", 200);
    let page = world.space(ANN).await;
    assert_eq!((&page["chats"], &page["laterChats"]), (&json!([]), &json!(1)));
}

#[tokio::test]
async fn an_older_chat_waits_for_the_end_when_its_edition_is_unknown() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    world.old_chat(ANN, "old", "Who rang the bell?", "Jory did.");
    world.edition("e1b", BOOK, &first_text());
    world.open_at(ANN, "e1b", "two", 1_000);
    assert_eq!(world.space(ANN).await["laterChats"], 1);
    let told = world.told(ANN, "search_chats", json!({"query": "bell"})).await;
    assert_eq!(told["chats"], json!([]), "{told}");
}

#[tokio::test]
async fn a_later_quote_makes_its_question_late() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    let thread = world.chat(ANN).await;
    let quote = "Secret 60: Mara lost the lantern to Corvane.";
    let context = json!([{"kind": "quote", "label": "Page", "book": BOOK, "quote": quote}]);
    world
        .ask_with(ANN, &thread, "What is this about?", context, vec![say(&["A loss."])])
        .await;
    let page = world.space(ANN).await;
    assert_eq!(
        (&page["chatCount"], &page["laterChats"]),
        (&json!(1), &json!(0)),
        "its title was typed here: {page}"
    );
    assert!(
        !page["chats"][0]["preview"].as_str().unwrap().contains("loss"),
        "{page}"
    );
    let told = world.told(ANN, "search_chats", json!({"query": "about loss"})).await;
    assert_eq!(told["chats"], json!([]), "{told}");
}

#[tokio::test]
async fn reading_the_list_first_doesnt_change_where_a_question_was_asked() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    world.old_chat(ANN, "old", "Who rang the bell?", "Jory did.");
    world.open_at(ANN, "e1", "one", 200);
    let now = wordperch_intelligence_api::tasks::store::now_ms();
    world.unanswered(ANN, "new", "What is this stone?", now);
    world.unanswered(ANN, "old", "And who rang it twice?", now);
    let page = world.space(ANN).await;
    assert_eq!(
        (&page["chats"][0]["title"], &page["laterChats"]),
        (&json!("What is this stone?"), &json!(1))
    );
    assert!(
        !page.to_string().contains("rang"),
        "an older chat is no nearer for being asked again: {page}"
    );
}

#[tokio::test]
async fn an_answer_is_ahead_by_its_place_and_not_by_a_number() {
    let world = World::new();
    for (id, place) in [("near", Some(50)), ("far", Some(700)), ("nowhere", None)] {
        world.old_chat(ANN, id, "What is the lantern for?", "For the ships.");
        let answer = format!("{id}-2");
        if let Some(place) = place {
            world
                .db
                .execute(
                    "INSERT INTO ai_place VALUES('message', ?, 'e1', 0, ?, 1, ?)",
                    rusqlite::params![answer, place, BOOK],
                )
                .unwrap();
        }
    }
    let at = |offset| Sight {
        fences: vec![Fence {
            book: BOOK.to_owned(),
            edition: "e1".to_owned(),
            section: 0,
            offset,
        }],
        shut: Vec::new(),
    };
    let ahead = |id: &str, offset| {
        let found = <Tested as Services>::AiSpaces::answers_ahead(&world.db, id, &at(offset)).unwrap();
        found.contains(&format!("{id}-2"))
    };
    assert_eq!((ahead("near", 100), ahead("far", 100)), (false, true));
    assert_eq!((ahead("near", 700), ahead("far", 700)), (false, false));
    assert!(ahead("nowhere", 700), "without a place it isn't recalled");
}
