use axum::http::Method;
use serde_json::json;

use super::super::super::space::tests::script::{Step, keep, say};
use super::super::super::space::tests::world::{ANN, BOB, BOOK, OTHER_BOOK, World};
use super::{ROAD, both, change, chat_in, delete, ids, made, moved, page, project};

#[tokio::test]
async fn a_project_is_made_renamed_and_given_other_books() {
    let world = World::new();
    let (status, project) = made(
        &world,
        ANN,
        json!({"name": "  Rivers  ", "goal": "Compare the two.", "books": [OTHER_BOOK, BOOK]}),
    )
    .await;
    assert_eq!(status, 200, "{project}");
    assert_eq!(
        (&project["name"], &project["goal"]),
        (&json!("Rivers"), &json!("Compare the two."))
    );
    let id = project["id"].as_str().unwrap();
    let books = |page: &serde_json::Value| {
        let books = page["books"].as_array().unwrap().iter();
        books.map(|book| book["id"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(books(&project), [OTHER_BOOK, BOOK], "in the order they were chosen");
    assert!(!project["books"][0]["title"].as_str().unwrap().is_empty(), "{project}");
    let (status, changed) = change(&world, id, json!({"name": "Lights", "goal": "", "books": [BOOK]})).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!((&changed["name"], &changed["goal"]), (&json!("Lights"), &json!("")));
    assert_eq!(books(&changed), [BOOK]);
    let listed = world.get(ANN, "me/ai/projects").await;
    assert_eq!(listed["projects"].as_array().unwrap().len(), 1);
    assert_eq!(delete(&world, id, "").await, 204);
    assert_eq!(world.get(ANN, "me/ai/projects").await["projects"], json!([]));
}

#[tokio::test]
async fn a_project_needs_a_name_and_books_its_reader_may_open() {
    let world = World::new();
    let many: Vec<String> = (0..21).map(|n| format!("work-{n}")).collect();
    for (body, status, code) in [
        (json!({"name": " "}), 422, "invalid_ai_project"),
        (json!({"name": "n".repeat(81)}), 422, "invalid_ai_project"),
        (json!({"name": "A", "goal": "g".repeat(201)}), 422, "invalid_ai_project"),
        (json!({"name": "A", "books": [BOOK, BOOK]}), 422, "invalid_ai_project"),
        (json!({"name": "A", "books": ["work-unknown"]}), 404, "book_not_found"),
        (json!({"name": "A", "books": many}), 409, "ai_project_full"),
    ] {
        let (answered, told) = made(&world, ANN, body.clone()).await;
        assert_eq!((answered, &told["code"]), (status, &json!(code)), "{body}");
    }
    assert_eq!(world.count("SELECT count(*) FROM ai_project"), 0);
    for n in 0..50 {
        let (status, told) = made(&world, ANN, json!({"name": format!("Project {n}")})).await;
        assert_eq!(status, 200, "{told}");
    }
    let (status, told) = made(&world, ANN, json!({"name": "One more"})).await;
    assert_eq!((status, &told["code"]), (409, &json!("too_many_ai_projects")));
}

#[tokio::test]
async fn nobody_else_sees_or_changes_a_project() {
    let world = World::new();
    let id = both(&world).await;
    let thread = chat_in(&world, &id, Some(BOOK)).await;
    assert_eq!(world.get(BOB, "me/ai/projects").await["projects"], json!([]));
    let path = format!("me/ai/projects/{id}");
    let name = json!({"name": "Mine now"});
    for (method, path, body) in [
        (Method::GET, format!("{path}/space"), None),
        (Method::PATCH, path.clone(), Some(&name)),
        (Method::DELETE, format!("{path}/known"), None),
        (Method::DELETE, format!("{path}?chats=delete"), None),
        (Method::DELETE, path.clone(), None),
    ] {
        let (status, told) = world.send(BOB, method, &path, body).await;
        assert_eq!(
            (status, &told["code"]),
            (404, &json!("ai_project_not_found")),
            "{path}: {told}"
        );
    }
    let theirs = world.chat(BOB).await;
    let into = json!({"project": id});
    let (status, _) = world
        .send(BOB, Method::PATCH, &format!("me/ai/threads/{theirs}"), Some(&into))
        .await;
    assert_eq!(status, 404);
    let start = json!({"mode": "ask", "project": id});
    assert_eq!(
        world.send(BOB, Method::POST, "me/ai/threads", Some(&start)).await.0,
        404
    );
    let seen = page(&world, &id).await;
    assert_eq!(
        (ids(&seen["chats"]), &seen["project"]["name"]),
        (vec![thread.as_str()], &json!("Rivers and lights"))
    );
}

#[tokio::test]
async fn a_chat_moves_into_a_project_with_its_book_and_back_again() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    world
        .ask(
            ANN,
            &thread,
            "Who built the road?",
            vec![keep(ROAD), say(&["Nobody knows."])],
        )
        .await;
    let id = project(&world, &[OTHER_BOOK]).await;
    let (status, told) = moved(&world, &thread, &id).await;
    assert_eq!(status, 200, "{told}");
    assert_eq!(
        (&told["project"], &told["projectName"], &told["book"]),
        (&json!(id), &json!("Rivers and lights"), &json!(BOOK))
    );
    let book = world.space(ANN).await;
    assert_eq!((&book["chats"], &book["known"]), (&json!([]), &json!([])));
    assert_eq!(
        book["moved"],
        json!([{"project": id, "name": "Rivers and lights", "chats": 1}])
    );
    let shared = page(&world, &id).await;
    assert_eq!(ids(&shared["chats"]), [thread.as_str()]);
    assert_eq!(shared["known"][0]["text"], ROAD, "what it settled goes along: {shared}");
    let books = shared["project"]["books"].as_array().unwrap();
    assert_eq!((books.len(), &books[1]["id"]), (2, &json!(BOOK)), "its book is added");
    let (status, told) = moved(&world, &thread, "").await;
    assert_eq!((status, told.get("project")), (200, None), "{told}");
    let book = world.space(ANN).await;
    assert_eq!(
        (ids(&book["chats"]), &book["known"][0]["text"], &book["moved"]),
        (vec![thread.as_str()], &json!(ROAD), &json!([]))
    );
    let shared = page(&world, &id).await;
    assert_eq!((&shared["chats"], &shared["known"]), (&json!([]), &json!([])));
}

#[tokio::test]
async fn a_chat_that_is_no_conversation_or_is_being_answered_stays_where_it_is() {
    let world = World::new();
    let id = both(&world).await;
    let recap = json!({"mode": "recap", "book": BOOK});
    let (_, made) = world.send(ANN, Method::POST, "me/ai/threads", Some(&recap)).await;
    let (status, told) = moved(&world, made["id"].as_str().unwrap(), &id).await;
    assert_eq!((status, &told["code"]), (422, &json!("invalid_ai_thread")));
    let thread = world.chat(ANN).await;
    world.begin(ANN, &thread, "Who built the road?", vec![Step::Hang]).await;
    world.script.reached.notified().await;
    let (status, told) = moved(&world, &thread, &id).await;
    assert_eq!((status, &told["code"]), (409, &json!("ai_thread_busy")));
}

#[tokio::test]
async fn a_project_stays_as_it_is_while_one_of_its_chats_is_answered() {
    let world = World::new();
    let id = both(&world).await;
    let thread = chat_in(&world, &id, None).await;
    world
        .begin(ANN, &thread, "Which river is older?", vec![Step::Hang])
        .await;
    world.script.reached.notified().await;
    let (status, told) = change(&world, &id, json!({"books": [BOOK]})).await;
    assert_eq!((status, &told["code"]), (409, &json!("ai_thread_busy")));
    assert_eq!(delete(&world, &id, "?chats=keep").await, 409);
    assert_eq!(change(&world, &id, json!({"name": "Renamed"})).await.0, 200);
    assert_eq!(page(&world, &id).await["project"]["name"], "Renamed");
}

#[tokio::test]
async fn deleting_a_project_keeps_its_chats_or_takes_them_along() {
    let world = World::new();
    let id = both(&world).await;
    let about = chat_in(&world, &id, Some(BOOK)).await;
    let across = chat_in(&world, &id, None).await;
    let asked = vec![keep(ROAD), say(&["Nobody knows."])];
    world.ask(ANN, &about, "Who built the road?", asked).await;
    world
        .ask(ANN, &across, "Which is older?", vec![say(&["The river."])])
        .await;
    assert_eq!(delete(&world, &id, "?chats=later").await, 422);
    assert_eq!(delete(&world, &id, "").await, 204);
    let book = world.space(ANN).await;
    assert_eq!(ids(&book["chats"]), [about.as_str()], "{book}");
    assert_eq!(book["known"][0]["text"], ROAD);
    let all = world.get(ANN, "me/ai/threads").await;
    assert_eq!(ids(&all["threads"]).len(), 2, "{all}");
    let again = project(&world, &[]).await;
    for thread in [&about, &across] {
        assert_eq!(moved(&world, thread, &again).await.0, 200);
    }
    assert_eq!(delete(&world, &again, "?chats=delete").await, 204);
    assert_eq!(world.get(ANN, "me/ai/threads").await["threads"], json!([]));
    for table in [
        "ai_thread",
        "ai_message",
        "ai_memory",
        "ai_place",
        "ai_project",
        "ai_chat_book",
    ] {
        assert_eq!(world.count(&format!("SELECT count(*) FROM {table}")), 0, "{table}");
    }
}

#[tokio::test]
async fn a_book_taken_out_takes_its_own_chats_and_what_came_from_it() {
    let world = World::new();
    let id = both(&world).await;
    let lantern = chat_in(&world, &id, Some(BOOK)).await;
    let river = chat_in(&world, &id, Some(OTHER_BOOK)).await;
    world
        .ask(ANN, &lantern, "The road?", vec![keep(ROAD), say(&["Old."])])
        .await;
    let ferry = keep("Likes the ferry scenes most.");
    world.ask(ANN, &river, "The ferry?", vec![ferry, say(&["Slow."])]).await;
    let (status, told) = change(&world, &id, json!({"books": [OTHER_BOOK]})).await;
    assert_eq!(status, 200, "{told}");
    let shared = page(&world, &id).await;
    assert_eq!(ids(&shared["chats"]), [river.as_str()]);
    let known = shared["known"].as_array().unwrap();
    assert_eq!(known.len(), 1, "{shared}");
    assert_eq!(known[0]["text"], "Likes the ferry scenes most.");
    assert_eq!(ids(&world.space(ANN).await["chats"]), [lantern.as_str()]);
}

#[tokio::test]
async fn what_a_project_knows_is_corrected_and_forgotten_with_its_sources() {
    let world = World::new();
    let id = both(&world).await;
    let thread = chat_in(&world, &id, None).await;
    world
        .ask(ANN, &thread, "The road?", vec![keep(ROAD), say(&["Old."])])
        .await;
    let known = page(&world, &id).await["known"][0].clone();
    assert_eq!(known["sources"][0]["thread"], thread.as_str(), "{known}");
    let path = format!("me/ai/known/{}", known["id"].as_str().unwrap());
    let words = json!({"text": "The road is what I care about."});
    assert_eq!(world.send(ANN, Method::PATCH, &path, Some(&words)).await.0, 200);
    let corrected = page(&world, &id).await["known"][0].clone();
    assert_eq!(
        (&corrected["text"], &corrected["byReader"]),
        (&words["text"], &json!(true))
    );
    assert_eq!(world.send(ANN, Method::DELETE, &path, None).await.0, 204);
    assert_eq!(page(&world, &id).await["known"], json!([]));
    let ferry = keep("Likes the ferry scenes most.");
    world
        .ask(ANN, &thread, "The ferry?", vec![ferry, say(&["Slow."])])
        .await;
    let all = format!("me/ai/projects/{id}/known");
    assert_eq!(world.send(ANN, Method::DELETE, &all, None).await.0, 204);
    let shared = page(&world, &id).await;
    assert_eq!((&shared["known"], &shared["chatCount"]), (&json!([]), &json!(1)));
}

#[tokio::test]
async fn only_the_reader_hears_that_their_project_changed() {
    let world = World::new();
    let (mine, theirs) = (world.follow(ANN), world.follow(BOB));
    let id = both(&world).await;
    let (mine, theirs) = tokio::join!(mine, theirs);
    let told = json!({"type": "project", "project": id});
    assert!(mine.contains(&told), "{mine:?}");
    assert_eq!(theirs, Vec::<serde_json::Value>::new());
}
