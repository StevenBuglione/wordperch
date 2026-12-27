use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, header};
use serde_json::{Value, json};
use wordperch_mcp_api::tools::{Offers, Tools as _};

use super::super::super::super::mcp::{Route, serve};
use super::script::Step;
use super::world::{ANN, BOOK, OTHER_BOOK, World};
use crate::{Services, Tested};

const MARKS: [&str; 3] = ["Zither", "music-plugin", "Verandah"];

fn listens(world: &World) {
    let music = format!(
        "INSERT INTO reader_music VALUES('{ANN}','{BOOK}','','','album','music-plugin','a-1','Zither Nocturnes',1),
             ('{ANN}','{BOOK}','e1','one','track','music-plugin','t-1','Zither at Dusk',1),
             ('{ANN}','{OTHER_BOOK}','','','album','music-plugin','a-2','Zither for Two',1);
         INSERT INTO reader_music_book VALUES('{ANN}','{BOOK}',1,1),('{ANN}','{OTHER_BOOK}',1,1);
         INSERT INTO music_access VALUES('{ANN}','music-plugin',1);
         INSERT INTO music_destination VALUES('{ANN}','music-plugin','v','Verandah',1,1,NULL);
         INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{OTHER_BOOK}',1,1);"
    );
    world.db.execute_batch(&music).unwrap();
}

fn silent(what: &str, text: &str) {
    let found: Vec<&str> = MARKS.into_iter().filter(|mark| text.contains(mark)).collect();
    assert!(found.is_empty(), "{what} tells an AI about music: {found:?} in {text}");
}

fn arguments(tool: &str) -> Value {
    match tool {
        "get_chapter" | "go_to_chapter" => json!({"chapter": 1}),
        "search_book" | "search_chats" => json!({"query": "music"}),
        "xray" => json!({"name": "Mara"}),
        "read_chat" => json!({"chat": "c1"}),
        "remember" => json!({"text": "Likes the ferry scenes most.", "kind": "view"}),
        "forget" => json!({"item": "k1"}),
        "render_card" => json!({"kind": "quiz", "data": {"title": "Bells"}}),
        "write_note" => json!({"words": "Hm."}),
        _ => json!({}),
    }
}

#[tokio::test]
async fn no_model_hears_what_plays_or_which_music_goes_with_a_book() {
    let world = World::new();
    listens(&world);
    world.read(ANN, "e1", "one", 900);
    let tools = <Tested as Services>::McpTools::turn_names(Offers {
        nothing: false,
        book: true,
        acts: true,
        chats: true,
        passage: false,
        project: false,
        pages: false,
        helpers: false,
    });
    assert!(tools.len() > 10, "{tools:?}");
    for book in [Some(BOOK), None] {
        let thread = world.chat_about(ANN, book).await;
        let offered = |tool: &&str| book.is_some() || ["search_library", "read_conversation"].contains(tool);
        let steps = tools.iter().copied().filter(offered);
        let steps = steps.map(|tool| Step::Call(tool, arguments(tool))).collect();
        world.ask(ANN, &thread, "What music goes with this book?", steps).await;
        silent("the request", &format!("{:?}", world.script.asked.lock().unwrap()));
        let told = format!("{:?}", world.script.told.lock().unwrap());
        assert!(told.contains(BOOK), "the tools do answer: {told}");
        silent("a tool", &told);
    }
}

async fn agent_asks(world: &World, token: &str, method: &str, params: &Value) -> Value {
    let message = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let request = Request::builder()
        .method(Method::POST)
        .uri("/mcp")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .body(Body::from(message.to_string()))
        .unwrap();
    let reply = Box::pin(serve(&world.api, request, Route::Post)).await.unwrap();
    let bytes = to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn no_agent_hears_of_music_from_any_tool() {
    let world = World::new();
    listens(&world);
    let token = format!("wpa_{}", "A".repeat(43));
    let key = "INSERT INTO api_key(id,principal_id,label,hint,verifier,allow_changes,created_at)
         VALUES('key',?1,'Agent','A',?2,1,1)";
    let verifier = wordperch_crypto::tokens::verifier(&token);
    world
        .db
        .execute(key, rusqlite::params![ANN, verifier.as_slice()])
        .unwrap();
    let listed = agent_asks(&world, &token, "tools/list", &json!({})).await;
    silent("the list of tools", &listed.to_string());
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert!(tools.len() > 5, "{listed}");
    let mut answers = String::new();
    for tool in tools {
        for arguments in [json!({}), json!({"book_id": BOOK}), json!({"query": "Zither"})] {
            let call = json!({"name": tool["name"], "arguments": arguments});
            let told = agent_asks(&world, &token, "tools/call", &call).await.to_string();
            silent(&call.to_string(), &told);
            answers.push_str(&told);
        }
    }
    assert!(answers.contains(BOOK), "the tools do answer: {answers}");
}
