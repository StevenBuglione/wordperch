use serde_json::json;
use tokio::task::JoinHandle;
use wordperch_harness_api::WorkState;
use wordperch_intelligence_api::voice::acts::{Answer, Call, Chapter, Command, Kept, Source, Typed};

use crate::actions::{Session, kept, library, reading};
use crate::world::{World, query};

fn during(world: &World) -> u64 {
    world.floor.turn("ann", "b1").unwrap()
}

fn asks(world: &World, command: Command, source: Source) -> JoinHandle<Answer> {
    let call = Call {
        command,
        plays: false,
        source,
    };
    tokio::spawn(world.floor.call("ann", "b1", call))
}

fn typed(world: &World, message: &str, text: &str, command: Command) -> JoinHandle<Answer> {
    let source = Source::Typed(Typed {
        message: message.into(),
        text: text.into(),
    });
    asks(world, command, source)
}

fn marked(world: &World) -> Vec<(String, i64)> {
    query(&world.store, |db| {
        let mut found = db.prepare("SELECT href, utf16_offset FROM reader_bookmark ORDER BY rowid")?;
        let places = found.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        places.collect()
    })
}

async fn turns_to(talk: &mut Session, href: &str, offset: i32) {
    let place = json!({"type": "place", "href": href, "offset": offset});
    talk.device.say(place).await;
    talk.nothing_more().await;
}

fn deeds() -> [(&'static str, Command); 9] {
    [
        ("Stop reading aloud.", Command::Pause),
        ("Continue reading.", Command::Continue),
        (
            "Go back one paragraph.",
            Command::Back {
                passages: 1,
                bare: false,
            },
        ),
        ("Go forward one paragraph.", Command::Forward { passages: 1 }),
        ("Go to chapter one.", Command::Chapter(Chapter::Numbered(1))),
        ("Take me back to where I was.", Command::Return),
        ("Bookmark this.", Command::Bookmark),
        ("Note that Mara lied.", Command::Note("Mara lied".into())),
        ("Undo that.", Command::Undo(None)),
    ]
}

#[tokio::test]
async fn no_deed_of_a_turn_is_judged_by_the_words_of_the_next() {
    const NOT_ASKED: Answer = Err("voice_action_not_asked");
    for (words, command) in deeds() {
        let world = library().await;
        let mut talk = Session::behind(&world, reading(14)).await;
        talk.says("What is this chapter about?").await;
        let before = Source::Said(during(&world));
        talk.says(words).await;
        let late = asks(&world, command.clone(), before);
        assert_eq!(late.await.unwrap(), NOT_ASKED, "{words}");
        talk.nothing_more().await;
        let now = Source::Said(during(&world));
        let _own = asks(&world, command, now);
        let frame = talk.device.json().await;
        let kind = frame["type"].as_str().unwrap();
        assert!(["action", "outcome", "question"].contains(&kind), "{words}: {frame}");
    }
}

#[tokio::test]
async fn an_agent_that_reports_its_work_acts_only_on_the_words_it_works_on() {
    const NOT_ASKED: Answer = Err("voice_action_not_asked");
    for (words, command) in deeds() {
        let world = library().await;
        let mut talk = Session::behind(&world, reading(14)).await;
        let call = |source| asks(&world, command.clone(), source);
        talk.says("What is this chapter about?").await;
        talk.works(WorkState::Started).await;
        let older = during(&world);
        talk.works(WorkState::Stopped).await;
        talk.says(words).await;
        let idle = Source::Said(during(&world));
        assert_eq!(call(idle).await.unwrap(), NOT_ASKED, "{words}: nobody works on it yet");
        talk.works(WorkState::Started).await;
        assert_eq!(call(Source::Said(older)).await.unwrap(), NOT_ASKED, "{words}");
        talk.nothing_more().await;
        let _own = call(Source::Said(during(&world)));
        let frame = talk.device.json().await;
        let kind = frame["type"].as_str().unwrap();
        assert!(["action", "outcome", "question"].contains(&kind), "{words}: {frame}");
    }
}

#[tokio::test]
async fn work_that_starts_just_before_the_words_arrive_belongs_to_them() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.works(WorkState::Started).await;
    talk.says("Bookmark this.").await;
    let source = Source::Said(during(&world));
    let saved = asks(&world, Command::Bookmark, source);
    assert_eq!(saved.await.unwrap().unwrap()["state"], "saved");
}

#[tokio::test]
async fn a_typed_bookmark_is_kept_where_the_reader_was_when_they_typed_it() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    world.floor.wrote("ann", "m1");
    turns_to(&mut talk, "c1.xhtml", 12).await;
    let first = typed(&world, "m1", "Bookmark this", Command::Bookmark);
    assert_eq!(first.await.unwrap().unwrap()["state"], "saved");
    talk.device.json().await;
    world.floor.wrote("ann", "m2");
    let second = typed(&world, "m2", "Bookmark this", Command::Bookmark);
    assert_eq!(second.await.unwrap().unwrap()["state"], "saved");
    talk.device.json().await;
    let places = [("c2.xhtml".to_owned(), 14), ("c1.xhtml".to_owned(), 12)];
    assert_eq!(marked(&world), places);
    let unseen = typed(&world, "m3", "Bookmark this", Command::Bookmark);
    assert_eq!(unseen.await.unwrap(), Err("voice_unclear_passage"));
    let unseen = typed(&world, "m4", "Note that Mara lied", Command::Note("Mara lied".into()));
    assert_eq!(unseen.await.unwrap(), Err("voice_unclear_passage"));
    assert_eq!(marked(&world), places);
}

#[tokio::test]
async fn a_typed_note_and_an_unsure_bookmark_show_the_place_they_would_keep() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    world.floor.wrote("ann", "m1");
    world.floor.wrote("ann", "m2");
    turns_to(&mut talk, "c1.xhtml", 12).await;
    let note = typed(&world, "m1", "Note that Mara lied", Command::Note("Mara lied".into()));
    assert_eq!(note.await.unwrap().unwrap()["state"], "asking");
    let question = talk.device.json().await;
    assert_eq!(question["quote"], "Gamma three.");
    assert_eq!(talk.confirms(&question, false).await["state"], "dismissed");
    let mark = typed(&world, "m2", "Yes please", Command::Bookmark);
    assert_eq!(mark.await.unwrap().unwrap()["state"], "asking");
    let question = talk.device.json().await;
    assert_eq!(question["place"], json!({"href": "c2.xhtml", "offset": 14}));
    assert_eq!(talk.confirms(&question, true).await["state"], "saved");
    assert_eq!(marked(&world), [("c2.xhtml".to_owned(), 14)]);
}

#[tokio::test]
async fn an_undo_never_takes_back_what_came_after_it_was_asked() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    world.floor.wrote("ann", "m1");
    world.floor.wrote("ann", "m2");
    talk.says("Bookmark this.").await;
    let source = Source::Said(during(&world));
    let saved = asks(&world, Command::Bookmark, source);
    assert_eq!(saved.await.unwrap().unwrap()["state"], "saved");
    talk.device.json().await;
    for (message, wanted) in [("m1", None), ("m2", Some(Kept::Bookmark))] {
        let late = typed(&world, message, "Undo the bookmark", Command::Undo(wanted));
        assert_eq!(late.await.unwrap(), Err("voice_nothing_to_undo"), "{wanted:?}");
        assert_eq!(talk.device.json().await["state"], "failed");
    }
    assert_eq!(kept(&world), (0, 1, 1));
    world.floor.wrote("ann", "m3");
    let undone = typed(&world, "m3", "Undo the bookmark", Command::Undo(None));
    assert_eq!(undone.await.unwrap().unwrap()["state"], "undone");
    assert_eq!(kept(&world), (0, 0, 1));
}

#[tokio::test]
async fn an_undo_during_a_move_or_a_question_leaves_an_older_bookmark_alone() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    assert_eq!(talk.asks("Bookmark this.", "bookmark").await["state"], "saved");
    let question = talk.asks("Note that Mara lied.", "note").await;
    let dropped = talk.asks("Undo that.", "undo").await;
    assert_eq!(
        (&dropped["id"], &dropped["state"]),
        (&question["id"], &json!("dismissed"))
    );
    assert_eq!(talk.device.json().await["state"], "dismissed");
    assert_eq!(kept(&world), (0, 1, 1), "only the note on the screen is dropped");
    let action = talk.asks("Go to chapter one.", "chapter").await;
    let unclear = talk.asks("Undo that.", "undo").await;
    assert_eq!(
        (&unclear["type"], &unclear["reason"]),
        (&json!("unclear"), &json!("action"))
    );
    assert_eq!(kept(&world), (0, 1, 1), "the move is still under way");
    assert_eq!(talk.performs(&action, false).await["state"], "done");
}

#[tokio::test]
async fn a_yes_begun_before_the_question_was_shown_answers_nothing() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    world.floor.wrote("ann", "m1");
    talk.starts();
    talk.nothing_more().await;
    let note = typed(&world, "m1", "Note that Mara lied", Command::Note("Mara lied".into()));
    assert_eq!(note.await.unwrap().unwrap()["state"], "asking");
    assert_eq!(talk.device.json().await["type"], "question");
    talk.heard("Yes.", true).await;
    talk.nothing_more().await;
    assert_eq!(kept(&world), (0, 0, 0));
    talk.says("Yes, save it.").await;
    assert_eq!(talk.device.json().await["state"], "saved");
    assert_eq!(kept(&world), (1, 0, 1));
}

#[tokio::test]
async fn an_older_request_never_replaces_the_question_of_a_newer_one() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    world.floor.wrote("ann", "m1");
    talk.says("Note that Mara lied.").await;
    let source = Source::Said(during(&world));
    let note = asks(&world, Command::Note("Mara lied".into()), source);
    assert_eq!(note.await.unwrap().unwrap()["state"], "asking");
    let question = talk.device.json().await;
    let older = typed(&world, "m1", "Note that Jory lied", Command::Note("Jory lied".into()));
    assert_eq!(older.await.unwrap(), Err("voice_question_open"));
    talk.says("Yes.").await;
    let saved = talk.device.json().await;
    assert_eq!((&saved["id"], &saved["state"]), (&question["id"], &json!("saved")));
    let body: String = query(&world.store, |db| {
        db.query_row("SELECT body FROM reader_note", [], |row| row.get(0))
    });
    assert_eq!(body, "Mara lied.");
}

#[tokio::test]
async fn an_older_request_never_overrides_where_a_newer_one_took_the_reader() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    world.floor.wrote("ann", "m1");
    talk.says("Go to chapter one.").await;
    let source = Source::Said(during(&world));
    let moved = asks(&world, Command::Chapter(Chapter::Numbered(1)), source);
    let action = talk.device.json().await;
    assert_eq!(talk.performs(&action, false).await["state"], "done");
    assert_eq!(moved.await.unwrap().unwrap()["state"], "done");
    let steering = deeds().into_iter().filter(|(_, command)| command.steers());
    for (words, command) in steering {
        let late = typed(&world, "m1", words, command);
        assert_eq!(late.await.unwrap(), Err("voice_action_not_asked"), "{words}");
    }
    talk.nothing_more().await;
    world.floor.wrote("ann", "m2");
    let back = typed(&world, "m2", "Take me back to where I was.", Command::Return);
    let action = talk.device.json().await;
    assert_eq!(action["place"], json!({"href": "c2.xhtml", "offset": 14}));
    talk.performs(&action, false).await;
    assert_eq!(back.await.unwrap().unwrap()["state"], "done");
}
