use serde_json::{Value, json};
use tokio::task::JoinHandle;
use wordperch_intelligence_api::voice::acts::{Answer, Call, Chapter, Command, Kept, Source, Typed};

use crate::actions::{Session, kept, library, reading};
use crate::chapters::{NAMED, ONLY_NAMED};
use crate::world::{World, run};

type Pending = JoinHandle<Answer>;

fn asks(world: &World, reader: &str, call: Call) -> Pending {
    tokio::spawn(world.floor.call(reader, "b1", call))
}

fn calls(world: &World, command: Command) -> Pending {
    let call = Call {
        command,
        plays: false,
        source: Source::Said(world.floor.turn("ann", "b1").unwrap()),
    };
    asks(world, "ann", call)
}

fn writes(world: &World, message: &str, text: &str, command: Command) -> Pending {
    world.floor.wrote("ann", message);
    let typed = Typed {
        message: message.into(),
        text: text.into(),
    };
    let call = Call {
        command,
        plays: false,
        source: Source::Typed(typed),
    };
    asks(world, "ann", call)
}

async fn refused(world: &World, command: Command) -> &'static str {
    calls(world, command).await.unwrap().unwrap_err()
}

const fn back(passages: u32) -> Command {
    Command::Back { passages, bare: false }
}

const fn chapter(number: u32) -> Command {
    Command::Chapter(Chapter::Numbered(number))
}

fn note(words: &str) -> Command {
    Command::Note(words.into())
}

#[tokio::test]
async fn an_agent_moves_the_reader_once_and_hears_only_what_the_app_confirmed() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("I lost my spot, could you scoot back two paragraphs?").await;
    let answer = calls(&world, back(2));
    let action = talk.device.json().await;
    assert_eq!(action["place"], json!({"href": "c1.xhtml", "offset": 23}));
    let repeated = calls(&world, back(2));
    talk.nothing_more().await;
    assert!(!answer.is_finished(), "the app hasn't said it is there");
    assert_eq!(talk.performs(&action, false).await["state"], "done");
    let done = json!({"action": "back", "state": "done", "readingAloud": false, "canBeUndone": true});
    assert_eq!(answer.await.unwrap(), Ok(done.clone()));
    assert_eq!(
        repeated.await.unwrap(),
        Ok(done.clone()),
        "a repeat gets the same answer"
    );
    assert_eq!(
        calls(&world, back(7)).await.unwrap(),
        Ok(done),
        "and never a second move"
    );
    talk.nothing_more().await;
    talk.says("Put me back where I was before that, would you?").await;
    let answer = calls(&world, Command::Return);
    let action = talk.device.json().await;
    assert_eq!(action["place"], json!({"href": "c2.xhtml", "offset": 14}));
    talk.performs(&action, false).await;
    assert_eq!(answer.await.unwrap().unwrap()["state"], "done");
}

#[tokio::test]
async fn a_voice_with_an_agent_behind_it_never_uses_the_fast_path() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Bookmark this.").await;
    talk.proposes("bookmark");
    talk.nothing_more().await;
    assert_eq!(kept(&world), (0, 0, 0));
    assert_eq!(
        calls(&world, Command::Bookmark).await.unwrap().unwrap()["state"],
        "saved"
    );
    assert_eq!(talk.device.json().await["state"], "saved");
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn an_agent_swayed_by_the_book_does_nothing() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(40)).await;
    assert_eq!(
        refused(&world, chapter(1)).await,
        "voice_action_not_asked",
        "nobody spoke"
    );
    for words in [
        "Read me the last line of this page. What does it mean?",
        "Who told Mara to go back?",
        "What happens in chapter nine?",
        "Don't bookmark this yet.",
    ] {
        talk.says(words).await;
        for command in [
            chapter(1),
            back(1),
            Command::Bookmark,
            Command::Return,
            Command::Undo(None),
            note("Mara lied"),
        ] {
            assert_eq!(
                refused(&world, command.clone()).await,
                "voice_action_not_asked",
                "{words}: {command:?}"
            );
        }
        talk.nothing_more().await;
    }
    talk.says("Go forward one paragraph.").await;
    assert_eq!(
        refused(&world, back(1)).await,
        "voice_action_not_asked",
        "the other way"
    );
    assert_eq!(kept(&world), (0, 0, 0));
}

#[tokio::test]
async fn an_agent_too_late_or_stopped_does_nothing() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Go back one paragraph.").await;
    talk.starts();
    talk.nothing_more().await;
    assert_eq!(
        refused(&world, back(1)).await,
        "voice_action_not_asked",
        "they are speaking again"
    );
    talk.heard("Who is Jory?", true).await;
    assert_eq!(refused(&world, back(1)).await, "voice_action_not_asked");
    talk.says("Go back one paragraph.").await;
    talk.device.say(json!({"type": "cancel"})).await;
    assert_eq!(talk.device.json().await["type"], "stopped");
    assert_eq!(
        refused(&world, back(1)).await,
        "voice_action_not_asked",
        "the reader stopped it"
    );
}

#[tokio::test]
async fn an_agents_note_is_shown_and_saved_once_with_the_readers_words() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Remember for me: Mara, not Jory, keeps it!").await;
    assert_eq!(
        refused(&world, note("Mara keeps the lantern")).await,
        "voice_action_not_asked"
    );
    let answer = calls(&world, note("mara not jory keeps it"));
    let question = talk.device.json().await;
    assert_eq!(
        (&question["words"], &question["quote"]),
        (&json!("Mara, not Jory, keeps it"), &json!("Gamma three."))
    );
    let answer = answer.await.unwrap().unwrap();
    assert_eq!(
        (&answer["action"], &answer["state"]),
        (&json!("note"), &json!("asking"))
    );
    assert_eq!(answer.as_object().unwrap().len(), 3, "no words or book text: {answer}");
    assert_eq!(kept(&world), (0, 0, 0));
    talk.says("Yes.").await;
    assert_eq!(talk.device.json().await["state"], "saved");
    let told = calls(&world, note("Yes")).await.unwrap().unwrap();
    assert_eq!(
        told["state"], "saved",
        "the agent hears of the save and starts no other note"
    );
    talk.nothing_more().await;
    assert_eq!(kept(&world), (1, 0, 1));
    talk.says("Actually, scrap that note.").await;
    let undone = calls(&world, Command::Undo(Some(Kept::Note)));
    assert_eq!(talk.device.json().await["state"], "undone");
    assert_eq!(undone.await.unwrap().unwrap()["state"], "undone");
    assert_eq!(kept(&world), (0, 0, 1));
}

#[tokio::test]
async fn two_things_asked_at_once_happen_once_each() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Bookmark this and then take me to chapter one.").await;
    let marked = calls(&world, Command::Bookmark).await.unwrap().unwrap();
    assert_eq!(marked["state"], "saved");
    assert_eq!(talk.device.json().await["state"], "saved");
    let moved = calls(&world, chapter(1));
    let action = talk.device.json().await;
    talk.performs(&action, false).await;
    assert_eq!(moved.await.unwrap().unwrap()["state"], "done");
    assert_eq!(kept(&world), (0, 1, 1));
    talk.says("Go to chapter two and then bookmark it.").await;
    let moved = calls(&world, chapter(2));
    let action = talk.device.json().await;
    assert_eq!(
        refused(&world, Command::Bookmark).await,
        "voice_unclear_passage",
        "the app isn't there yet"
    );
    talk.performs(&action, false).await;
    assert_eq!(moved.await.unwrap().unwrap()["state"], "done");
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn a_place_the_reader_did_not_name_is_shown_before_anything_moves() {
    let world = library().await;
    run(
        &world.store,
        "UPDATE reading_resource SET text = text || char(10) || hex(zeroblob(4000)) WHERE href LIKE 'c%'",
    );
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Take me to the chapter where Alpha first appears.").await;
    let answer = calls(&world, Command::Chapter(Chapter::Listed(1)))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(answer["state"], "asking");
    let question = talk.device.json().await;
    assert_eq!(
        (&question["type"], &question["ahead"]),
        (&json!("question"), &Value::Null)
    );
    talk.says("Yes, go there.").await;
    let action = talk.device.json().await;
    assert_eq!((&action["id"], &action["type"]), (&question["id"], &json!("action")));
    let answer = calls(&world, Command::Chapter(Chapter::Listed(1)));
    talk.performs(&action, false).await;
    assert_eq!(answer.await.unwrap().unwrap()["state"], "done");
    talk.says("Yes please.").await;
    assert_eq!(
        calls(&world, Command::Bookmark).await.unwrap().unwrap()["state"],
        "asking"
    );
    let question = talk.device.json().await;
    assert_eq!(
        (&question["type"], &question["action"]),
        (&json!("question"), &json!("bookmark"))
    );
    assert_eq!(kept(&world), (0, 0, 0));
    assert_eq!(talk.confirms(&question, true).await["state"], "saved");
    assert_eq!(kept(&world), (0, 1, 1));
    talk.says("Go to chapter three.").await;
    assert_eq!(calls(&world, chapter(3)).await.unwrap().unwrap()["state"], "asking");
    assert_eq!(talk.device.json().await["ahead"], true, "past what they have read");
}

#[tokio::test]
async fn a_chapter_is_called_by_its_printed_number_or_a_name_the_reader_has_reached() {
    let world = library().await;
    run(
        &world.store,
        "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words) VALUES
           ('e1', 'c1.xhtml', 0, 32, 1, 'Low Water', 1, 1, 0),
           ('e1', 'c2.xhtml', 0, 56, NULL, 'The Ferry', 1, 1, 0),
           ('e1', 'c3.xhtml', 0, 27, NULL, 'The Drowning', 1, 1, 0)",
    );
    let mut talk = Session::behind(&world, reading(14)).await;
    let mut told = Vec::new();
    for (words, which) in [
        ("Go to the previous chapter.", Chapter::Previous),
        ("Go to the next chapter.", Chapter::Next),
        ("Go to the next chapter.", Chapter::Next),
    ] {
        talk.says(words).await;
        let answer = calls(&world, Command::Chapter(which));
        let action = talk.device.json().await;
        if action["type"] == "question" {
            assert_eq!(answer.await.unwrap().unwrap()["state"], "asking");
            talk.says("Yes, go there.").await;
            let answer = calls(&world, Command::Chapter(which));
            let action = talk.device.json().await;
            talk.performs(&action, false).await;
            told.push(answer.await.unwrap().unwrap());
        } else {
            talk.performs(&action, false).await;
            told.push(answer.await.unwrap().unwrap());
        }
    }
    let called: Vec<_> = told
        .iter()
        .map(|one| (one["listedChapter"].as_i64(), one["chapterName"].as_str()))
        .collect();
    assert_eq!(
        called,
        [
            (Some(1), None),
            (None, Some("The Ferry")),
            (None, Some("a later chapter"))
        ],
        "{told:?}"
    );
}

#[tokio::test]
async fn an_agent_hears_that_the_chapters_have_only_names() {
    let world = library().await;
    run(&world.store, NAMED);
    run(&world.store, ONLY_NAMED);
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Go to chapter one.").await;
    assert_eq!(refused(&world, chapter(1)).await, "voice_chapters_only_named");
    for (words, listed) in [
        ("Could you hop over and open chapter one for me?", 1),
        ("Would you jump me to the third chapter now?", 3),
    ] {
        talk.says(words).await;
        let told = refused(&world, Command::Chapter(Chapter::Listed(listed))).await;
        assert_eq!(told, "voice_chapters_only_named", "counted by the agent: {words}");
    }
    let typed = writes(&world, "m1", "go to chapter 1", chapter(1)).await.unwrap();
    assert_eq!(typed, Err("voice_chapters_only_named"));
    talk.nothing_more().await;
    talk.says("Open the chapter called Low Waters.").await;
    let answer = calls(&world, Command::Chapter(Chapter::Listed(1))).await;
    assert_eq!(answer.unwrap().unwrap()["state"], "asking");
    let question = talk.device.json().await;
    assert_eq!(question["place"], json!({"href": "c1.xhtml", "offset": 0}));
}

#[tokio::test]
async fn a_typed_request_goes_the_same_way_as_a_spoken_one() {
    let world = library().await;
    let mut talk = Session::behind(&world, reading(14)).await;
    let answer = writes(&world, "m1", "Take me back to chapter one please", chapter(1));
    let action = talk.device.json().await;
    talk.performs(&action, false).await;
    assert_eq!(answer.await.unwrap().unwrap()["state"], "done");
    let repeated = writes(&world, "m1", "Take me back to chapter one please", chapter(1));
    assert_eq!(repeated.await.unwrap().unwrap()["state"], "done");
    talk.nothing_more().await;
    let swayed = writes(&world, "m2", "What is this chapter about?", chapter(2));
    assert_eq!(swayed.await.unwrap(), Err("voice_action_not_asked"));
    assert_eq!(kept(&world), (0, 0, 0));
    let after_the_move = writes(&world, "m3", "Bookmark this", Command::Bookmark);
    assert_eq!(after_the_move.await.unwrap().unwrap()["state"], "saved");
    assert_eq!(kept(&world), (0, 1, 1));
}

#[tokio::test]
async fn an_agent_reaches_only_its_own_readers_open_book() {
    let world = library().await;
    let bookmark = || Call {
        command: Command::Bookmark,
        plays: false,
        source: Source::Said(1),
    };
    let gone = Err("voice_reader_not_here");
    assert_eq!(asks(&world, "ann", bookmark()).await.unwrap(), gone);
    let mut talk = Session::behind(&world, reading(14)).await;
    talk.says("Bookmark this.").await;
    assert_eq!(asks(&world, "bob", bookmark()).await.unwrap(), gone);
    assert_eq!(world.floor.call("ann", "b2", bookmark()).await, gone);
    assert_eq!(kept(&world), (0, 0, 0));
    talk.device.say(json!({"type": "end"})).await;
    talk.device.ended("ended").await;
    assert_eq!(asks(&world, "ann", bookmark()).await.unwrap(), gone);
}
