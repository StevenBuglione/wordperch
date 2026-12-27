use std::path::Path;

use axum::http::Method;
use rusqlite::{Connection, params};
use serde_json::json;
use wordperch_store::replace::{Outcome, Restoration};
use wordperch_store::{DATABASE_FILE, snapshot};

use super::script::{Step, keep, say};
use super::world::{ANN, BOB, BOOK, OTHER_BOOK, World};

const THEORY: &str = "Suspects Mara hid the lantern herself.";
const FERRY: &str = "Likes the ferry scenes most.";
const ROAD: &str = "Wonders who built the stone road.";

async fn taught(world: &World, reader: &str, steps: Vec<Step>) -> String {
    world.read(reader, "e1", "one", 900);
    let thread = world.chat(reader).await;
    world.ask(reader, &thread, "What do you make of it?", steps).await;
    thread
}

async fn item(world: &World, reader: &str, text: &str) -> String {
    let page = world.space(reader).await;
    let known = page["known"].as_array().unwrap();
    let found = known.iter().find(|item| item["text"] == text);
    found.unwrap_or_else(|| panic!("{text}: {page}"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn delete(world: &World, path: &str) {
    assert_eq!(world.send(ANN, Method::DELETE, path, None).await.0, 204, "{path}");
}

fn back_up(world: &World, to: &Path) {
    let store = world.api.store().unwrap();
    let at = || "2026-12-22T03:00:00Z".to_owned();
    snapshot::write(&store, to, None, &mut |_, _| true, &at).unwrap();
}

fn restored(backup: &Path, state: &Path) -> Connection {
    let assets = state.join("assets");
    let restoration = Restoration::new(state, &assets);
    restoration.stage(backup).unwrap();
    assert_eq!(restoration.open(&|| Ok(())).unwrap().0, Outcome::Restored);
    Connection::open(state.join(DATABASE_FILE)).unwrap()
}

fn over_today(world: &World, backup: &Path, state: &Path) -> Connection {
    world.api.store().unwrap().backup(state.join(DATABASE_FILE)).unwrap();
    restored(backup, state)
}

fn texts(db: &Connection, sql: &str, reader: &str) -> Vec<String> {
    let mut statement = db.prepare(sql).unwrap();
    let rows = statement.query_map([reader], |r| r.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

fn items(db: &Connection, reader: &str) -> Vec<String> {
    texts(
        db,
        "SELECT text FROM ai_memory WHERE principal_id=? ORDER BY text",
        reader,
    )
}

fn open_chats(db: &Connection, reader: &str) -> Vec<String> {
    texts(
        db,
        "SELECT DISTINCT thread_id FROM ai_message WHERE principal_id=? AND kept_out=0 ORDER BY 1",
        reader,
    )
}

fn search_is_right(db: &Connection, words: &str) -> Vec<String> {
    db.execute(
        "INSERT INTO ai_message_search(ai_message_search,rank) VALUES('integrity-check',1)",
        [],
    )
    .unwrap();
    let mut statement = db
        .prepare(
            "SELECT m.text FROM ai_message_search s JOIN ai_message m ON m.rowid=s.rowid
                WHERE ai_message_search MATCH ? ORDER BY m.text",
        )
        .unwrap();
    let rows = statement.query_map([words], |r| r.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

#[tokio::test]
async fn a_restore_never_brings_back_what_the_reader_forgot_since() {
    let world = World::new();
    let theory = taught(&world, ANN, vec![keep(THEORY), say(&["Mara had the key."])]).await;
    let ferry = taught(&world, ANN, vec![keep(FERRY), say(&["It crosses twice."])]).await;
    let road = taught(&world, ANN, vec![keep(ROAD), say(&["Nobody says."])]).await;
    taught(&world, BOB, vec![keep(THEORY), say(&["Perhaps."])]).await;
    let folder = tempfile::tempdir().unwrap();
    let backup = folder.path().join("backup");
    back_up(&world, &backup);

    let newer = json!({"text": "Now thinks Corvane took the lantern.", "kind": "view", "replaces": "k3"});
    let later = taught(&world, ANN, vec![Step::Call("remember", newer)]).await;
    assert_eq!(world.last_told()["kept"], true);
    let changed = item(&world, ANN, "Now thinks Corvane took the lantern.").await;
    delete(&world, &format!("me/ai/known/{changed}")).await;
    let gone = item(&world, ANN, ROAD).await;
    delete(&world, &format!("me/ai/known/{gone}")).await;
    delete(&world, &format!("me/ai/threads/{road}")).await;

    let state = tempfile::tempdir().unwrap();
    let db = over_today(&world, &backup, state.path());
    assert_eq!(
        items(&db, ANN),
        [FERRY],
        "an item forgotten under a newer wording stays forgotten too"
    );
    assert_eq!(items(&db, BOB), [THEORY], "another reader's are theirs");
    let mut open = vec![theory, ferry];
    open.sort();
    assert_eq!(
        open_chats(&db, ANN),
        open,
        "the chat it was learned from came back, still kept out"
    );
    assert!(!open_chats(&db, ANN).contains(&later));
    let again = tempfile::tempdir().unwrap();
    std::fs::copy(state.path().join(DATABASE_FILE), again.path().join(DATABASE_FILE)).unwrap();
    assert_eq!(
        items(&restored(&backup, again.path()), ANN),
        [FERRY],
        "nor the next restore"
    );
}

#[tokio::test]
async fn a_book_forgotten_since_the_backup_stays_forgotten() {
    let world = World::new();
    let first = taught(&world, ANN, vec![keep(THEORY), say(&["Mara had the key."])]).await;
    let folder = tempfile::tempdir().unwrap();
    let before = folder.path().join("before");
    back_up(&world, &before);
    delete(&world, &format!("me/ai/threads/{first}")).await;
    delete(&world, &format!("me/ai/books/{BOOK}/known")).await;
    let state = tempfile::tempdir().unwrap();
    let db = over_today(&world, &before, state.path());
    assert_eq!(items(&db, ANN), Vec::<String>::new());
    assert_eq!(
        open_chats(&db, ANN),
        Vec::<String>::new(),
        "even in a chat deleted first"
    );

    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let second = taught(&world, ANN, vec![keep(FERRY), say(&["It crosses twice."])]).await;
    let after = folder.path().join("after");
    back_up(&world, &after);
    let state = tempfile::tempdir().unwrap();
    let db = over_today(&world, &after, state.path());
    assert_eq!(
        (items(&db, ANN), open_chats(&db, ANN)),
        (vec![FERRY.to_owned()], vec![second])
    );
}

#[tokio::test]
async fn a_new_server_gets_every_item_in_the_backup() {
    let world = World::new();
    taught(&world, ANN, vec![keep(THEORY), say(&["Mara had the key."])]).await;
    let folder = tempfile::tempdir().unwrap();
    let backup = folder.path().join("backup");
    back_up(&world, &backup);
    let state = tempfile::tempdir().unwrap();
    wordperch_store::migrate(state.path(), &state.path().join("assets")).unwrap();
    assert_eq!(items(&restored(&backup, state.path()), ANN), [THEORY]);
}

#[tokio::test]
async fn search_finds_the_same_messages_after_a_restore() {
    let world = World::new();
    for (id, question) in [
        ("a", "Who rang the bell?"),
        ("b", "Why the lantern?"),
        ("c", "Whose bell is it?"),
    ] {
        world.old_chat(ANN, id, question, "Jory knows.");
    }
    delete(&world, "me/ai/threads/a").await;
    let folder = tempfile::tempdir().unwrap();
    let backup = folder.path().join("backup");
    back_up(&world, &backup);
    world.old_chat(ANN, "d", "Does the bell ring again?", "Twice.");
    delete(&world, "me/ai/threads/b").await;
    let state = tempfile::tempdir().unwrap();
    let db = over_today(&world, &backup, state.path());
    assert_eq!(search_is_right(&db, "bell"), ["Whose bell is it?"]);
    assert_eq!(search_is_right(&db, "lantern"), ["Why the lantern?"]);
    db.execute("DELETE FROM ai_thread WHERE id=?", params!["c"]).unwrap();
    assert_eq!(search_is_right(&db, "bell"), Vec::<String>::new());
}

#[tokio::test]
async fn a_project_comes_back_with_its_chats_and_without_what_was_forgotten_since() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let body = json!({"name": "Lights", "goal": "Compare them.", "books": [BOOK, OTHER_BOOK]});
    let (_, made) = world.send(ANN, Method::POST, "me/ai/projects", Some(&body)).await;
    let project = made["id"].as_str().unwrap().to_owned();
    let start = json!({"mode": "ask", "book": BOOK, "project": project});
    let (_, chat) = world.send(ANN, Method::POST, "me/ai/threads", Some(&start)).await;
    let thread = chat["id"].as_str().unwrap().to_owned();
    let steps = vec![keep(ROAD), say(&["Nobody says."])];
    world.ask(ANN, &thread, "Who built it?", steps).await;
    let folder = tempfile::tempdir().unwrap();
    let backup = folder.path().join("backup");
    back_up(&world, &backup);
    let state = tempfile::tempdir().unwrap();
    let db = over_today(&world, &backup, state.path());
    assert_eq!(items(&db, ANN), [ROAD], "nothing was forgotten yet");

    delete(&world, &format!("me/ai/projects/{project}/known")).await;
    let state = tempfile::tempdir().unwrap();
    let db = over_today(&world, &backup, state.path());
    assert_eq!(items(&db, ANN), Vec::<String>::new());
    assert_eq!(open_chats(&db, ANN), Vec::<String>::new());
    for (sql, wanted) in [
        ("SELECT name FROM ai_project WHERE principal_id=?", vec!["Lights"]),
        (
            "SELECT book_id FROM ai_project_book WHERE principal_id=? ORDER BY position",
            vec![BOOK, OTHER_BOOK],
        ),
        (
            "SELECT book_id FROM ai_chat_book WHERE principal_id=?",
            vec![OTHER_BOOK],
        ),
        (
            "SELECT project_id FROM ai_thread WHERE principal_id=?",
            vec![project.as_str()],
        ),
    ] {
        assert_eq!(texts(&db, sql, ANN), wanted, "{sql}");
    }
}
