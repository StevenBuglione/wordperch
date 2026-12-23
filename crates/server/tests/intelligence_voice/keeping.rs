use serde_json::json;
use wordperch_intelligence::voice::receipts;
use wordperch_intelligence::voice::session::Reading;
use wordperch_server::Domains;
use wordperch_store::Store;

use crate::actions::{Session, kept, library, reading};
use crate::world::{query, run};

#[tokio::test]
async fn a_note_is_shown_then_saved_once_with_the_readers_words() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let question = talk.asks("Note that Mara, not Jory, keeps it!", "note").await;
    assert_eq!(
        (&question["words"], &question["quote"], &question["place"]),
        (
            &json!("Mara, not Jory, keeps it!"),
            &json!("Gamma three."),
            &json!({"href": "c2.xhtml", "offset": 12})
        )
    );
    assert_eq!(kept(&world), (0, 0, 0), "nothing is written before a yes");
    talk.says("Yes, save it.").await;
    let saved = talk.device.json().await;
    assert_eq!(
        saved,
        json!({"type": "outcome", "id": question["id"], "action": "note", "state": "saved", "undo": true})
    );
    talk.proposes("note");
    talk.device
        .say(json!({"type": "confirm", "id": question["id"], "yes": true}))
        .await;
    talk.nothing_more().await;
    assert_eq!(kept(&world), (1, 0, 1));
    let undone = talk.asks("Undo that.", "undo").await;
    assert_eq!((&undone["state"], &undone["id"]), (&json!("undone"), &question["id"]));
    assert_eq!(kept(&world), (0, 0, 1));
}

#[tokio::test]
async fn a_saved_note_and_its_undo_outlive_a_restart() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let question = talk.asks("Note that Mara lied.", "note").await;
    assert_eq!(talk.confirms(&question, true).await["state"], "saved");
    let marked = talk.asks("Bookmark this.", "bookmark").await;
    let now = wordperch_store::now();
    let reopened = Store::open(world.folder().join(wordperch_store::DATABASE_FILE)).unwrap();
    for id in [&question["id"], &marked["id"]] {
        let id = id.as_str().unwrap().to_owned();
        let found = reopened.read(|db| receipts::find(db, "ann", &id, now)).unwrap();
        assert_eq!((found.undone, found.undoable), (false, true), "{found:?}");
        let undone = reopened
            .write(|tx| receipts::undo::<Domains>(tx, "ann", &id, now))
            .unwrap();
        assert_eq!((undone.undone, undone.undoable), (true, false));
    }
    assert_eq!(kept(&world), (0, 0, 2));
    let words: String = query(&world.store, |db| {
        db.query_row(
            "SELECT group_concat(kind || ' ' || target_id) FROM voice_action",
            [],
            |r| r.get(0),
        )
    });
    assert!(!words.contains("Mara"), "a receipt holds no words");
}

#[tokio::test]
async fn a_cancelled_forgotten_or_superseded_note_is_never_written() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let question = talk.asks("Note that Mara lied.", "note").await;
    assert_eq!(talk.confirms(&question, false).await["state"], "dismissed");
    let question = talk.asks("Note that Mara lied.", "note").await;
    talk.says("Who is Mara?").await;
    talk.says("Yes.").await;
    talk.nothing_more().await;
    talk.says("Pause.").await;
    talk.proposes("pause");
    let dismissed = talk.device.json().await;
    assert_eq!(
        (&dismissed["id"], &dismissed["state"]),
        (&question["id"], &json!("dismissed"))
    );
    assert_eq!(talk.device.json().await["action"], "pause");
    let question = talk.asks("Note that Mara lied.", "note").await;
    drop(talk);
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let receipt = world
        .store
        .read(|db| receipts::find(db, "ann", question["id"].as_str().unwrap(), 0));
    assert_eq!(receipt.unwrap_err().to_string(), "voice_action_not_found");
    assert_eq!(kept(&world), (0, 0, 0));
}

#[tokio::test]
async fn a_selection_is_quoted_exactly_and_a_pending_move_leaves_the_passage_unclear() {
    let world = library().await;
    let selected = Reading {
        until: Some(17),
        ..reading(12)
    };
    let mut talk = Session::open(&world, "ann", selected).await;
    assert_eq!(talk.asks("Note that it is Greek.", "note").await["quote"], "Gamma");
    let action = talk.asks("Go back a paragraph.", "back").await;
    assert_eq!(action["state"], "dismissed", "the note waits no longer");
    let action = talk.device.json().await;
    talk.says("Bookmark this.").await;
    talk.proposes("bookmark");
    assert_eq!(
        talk.device.json().await,
        json!({"type": "unclear", "reason": "passage"})
    );
    let outcome = talk.performs(&action, false).await;
    assert_eq!((&outcome["id"], &outcome["state"]), (&action["id"], &json!("done")));
    let saved = talk.asks("Bookmark this.", "bookmark").await;
    assert_eq!(saved["state"], "saved", "now the passage is clear");
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn a_bookmark_follows_the_reader_and_one_that_was_there_is_never_undone() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    talk.moved("Go to chapter one.", "chapter").await;
    assert_eq!(talk.asks("Bookmark this.", "bookmark").await["state"], "saved");
    let place: (String, i64, String) = query(&world.store, |db| {
        db.query_row("SELECT href, utf16_offset, excerpt FROM reader_bookmark", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
    });
    assert_eq!(place, ("c1.xhtml".into(), 0, "Chapter One Alpha one. Beta two.".into()));
    let mut later = Session::open(&world, "ann", reading(14)).await;
    later.moved("Go to chapter one.", "chapter").await;
    let already = later.asks("Bookmark this.", "bookmark").await;
    assert_eq!(
        (&already["state"], &already["undo"]),
        (&json!("already"), &json!(false))
    );
    let undone = later.asks("Undo the bookmark.", "undo").await;
    assert_eq!(undone["reason"], "voice_nothing_to_undo");
    let id = already["id"].as_str().unwrap();
    let refused = world.store.write(|tx| receipts::undo::<Domains>(tx, "ann", id, 0));
    assert_eq!(refused.unwrap_err().to_string(), "voice_action_changed");
    assert_eq!(kept(&world), (0, 1, 2));
}

#[tokio::test]
async fn undo_keeps_later_edits_and_refuses_another_reader_or_an_old_grant() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let mut ids = Vec::new();
    for _ in 0..2 {
        let question = talk.asks("Note that Mara lied.", "note").await;
        assert_eq!(talk.confirms(&question, true).await["state"], "saved");
        ids.push(question["id"].as_str().unwrap().to_owned());
    }
    let now = wordperch_store::now();
    let undo = |reader: &'static str, id: &str, at: i64| {
        let id = id.to_owned();
        let undone = world
            .store
            .write(move |tx| receipts::undo::<Domains>(tx, reader, &id, at));
        undone.map(|receipt| receipt.undone).map_err(|error| error.to_string())
    };
    assert_eq!(undo("bob", &ids[0], now), Err("voice_action_not_found".into()));
    let late = now + receipts::UNDO_SECONDS + 5;
    assert_eq!(undo("ann", &ids[0], late), Err("voice_action_expired".into()));
    run(
        &world.store,
        &format!(
            "UPDATE reader_note SET body='Edited elsewhere', revision=2 WHERE id='{}'",
            ids[1]
        ),
    );
    assert_eq!(undo("ann", &ids[1], now), Err("voice_action_changed".into()));
    let spoken = talk.asks("Undo that.", "undo").await;
    assert_eq!(
        (&spoken["state"], &spoken["reason"]),
        (&json!("failed"), &json!("voice_action_changed"))
    );
    assert_eq!(
        (undo("ann", &ids[0], now), undo("ann", &ids[0], now)),
        (Ok(true), Ok(true))
    );
    assert_eq!(kept(&world).0, 1, "only that note is gone, and the edited one stays");
}
