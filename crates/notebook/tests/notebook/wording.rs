use serde_json::json;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, StorySoFar};

use crate::tidying::{dropped, first_answer, line, next_session, note, packet, pages, session, tidy, titled, with};

#[test]
fn a_question_that_gets_a_number_or_a_name_wrong_is_not_asked() {
    for text in ["Would you wait six nights for a boat?", "Would you wait as Agnes does?"] {
        let bench = session();
        let packet = packet(&bench).unwrap();
        let mut answer = first_answer();
        answer["ask"]["text"] = text.into();
        assert_eq!(dropped(&packet, &answer), ["tidy_fact_not_in_the_book"], "{text}");
        tidy(&bench, &packet, &answer).unwrap();
        let pages = pages(&bench);
        assert!(titled(&pages, "Mara").blocks.iter().all(|block| block.kind != "prompt"));
    }
}

#[test]
fn a_person_a_note_names_is_linked_by_the_name_the_book_uses() {
    let bench = session();
    let packet = packet(&bench).unwrap();
    let answer = json!({"about": "fiction", "notes": [
        note("", "Old Tobias", "person", "He talks about the storm.", &["s2"]),
        note("", "The missing rope", "idea", "The storm took the rope, says Tobias. The old rope is gone.", &["s2"]),
    ]});
    tidy(&bench, &packet, &answer).unwrap();
    let pages = pages(&bench);
    let rope = titled(&pages, "The missing rope");
    assert_eq!(rope.links.len(), 1);
    assert_eq!(rope.links[0].page, titled(&pages, "Old Tobias").page.id);
    let linked = rope.blocks[0].spans.as_ref().unwrap();
    assert_eq!((linked[0].end, linked[1].end), (30, 36), "the name itself is the link");
}

#[test]
fn only_a_line_that_may_be_replaced_has_a_number() {
    let bench = session();
    tidy(&bench, &packet(&bench).unwrap(), &first_answer()).unwrap();
    next_session(&bench);
    let packet = packet(&bench).unwrap();
    let prompt = Notebook::asking(&packet).prompt;
    assert!(prompt.contains("  (the book) a promise was a promise"));
    assert!(prompt.contains("  (question) Why did her brother leave?"));
    let number = line(&packet, "Mara guessing");
    let page = packet
        .pages
        .iter()
        .position(|page| page.title == "The missing rope")
        .unwrap();
    let better = note(
        &format!("p{}", page + 1),
        "",
        "idea",
        "He left on purpose, rope or no rope.",
        &["s1"],
    );
    let answer = json!({"about": "fiction", "notes": [with(better, "replaces", json!(number))]});
    tidy(&bench, &packet, &answer).unwrap();
    let pages = pages(&bench);
    let rope = titled(&pages, "The missing rope");
    assert_eq!(rope.blocks[0].text, "He left on purpose, rope or no rope.");
}

#[test]
fn the_story_is_named_for_the_kind_of_book_and_read_in_paragraphs() {
    let bench = session();
    let packet = packet(&bench).unwrap();
    let answer = json!({"about": "nonfiction", "notes": [], "story": {"title": "The story so far",
        "text": "Mara lit the lamp. She waited.\n\nThe storm took the rope, says Tobias."}});
    tidy(&bench, &packet, &answer).unwrap();
    let pages = pages(&bench);
    let story = titled(&pages, "The argument so far");
    assert_eq!(
        story.blocks[0].text,
        "Mara lit the lamp. She waited.\n\nThe storm took the rope, says Tobias."
    );
}

#[test]
fn a_story_the_reader_rewrote_is_added_to_and_not_replaced() {
    let bench = session();
    tidy(&bench, &packet(&bench).unwrap(), &first_answer()).unwrap();
    let story = titled(&pages(&bench), "The story so far").clone();
    let mine = json!({"type": "change", "block": story.blocks[0].id, "text": "Mara waits. That is all."});
    bench.edit(&story.page.id, &[mine]);
    next_session(&bench);
    let packet = packet(&bench).unwrap();
    assert!(matches!(packet.story, StorySoFar::Theirs { .. }));
    let answer = json!({"about": "fiction", "notes": [],
        "story": {"title": "", "text": "Then a letter told her he had gone on purpose."}});
    tidy(&bench, &packet, &answer).unwrap();
    let texts = bench.texts(&story.page.id);
    assert_eq!(
        texts,
        [
            "Mara waits. That is all.",
            "Then a letter told her he had gone on purpose."
        ]
    );
}

#[test]
fn a_scrap_named_in_an_answer_stands_for_its_only_question() {
    let bench = session();
    tidy(&bench, &packet(&bench).unwrap(), &first_answer()).unwrap();
    next_session(&bench);
    let mut packet = packet(&bench).unwrap();
    let answer = json!({"about": "fiction", "notes": [], "answers": [{"question": "s1",
        "answer": "He left on purpose and isn't sorry.", "quote": "he had left on purpose"}]});
    let refused = Notebook::judged(&packet, &answer);
    assert_eq!(refused, Err("tidy_no_such_question"), "this scrap asks nothing");
    packet.questions[0].block.sources[0].id = Some(packet.scraps[0].id.clone());
    let mut two = packet.clone();
    two.questions.push(packet.questions[0].clone());
    assert_eq!(
        Notebook::judged(&two, &answer),
        Err("tidy_no_such_question"),
        "one of two"
    );
    tidy(&bench, &packet, &answer).unwrap();
    let pages = pages(&bench);
    let block = &titled(&pages, "Her brother's leaving").blocks[0];
    assert_eq!(block.text, "Why did her brother leave?");
    assert_eq!(
        block.fields.as_ref().unwrap()["answer"],
        "He left on purpose and isn't sorry."
    );
}

#[test]
fn a_question_already_answered_gets_its_own_page_when_it_names_nobody() {
    let bench = session();
    let packet = packet(&bench).unwrap();
    let answer = json!({"about": "fiction", "notes": [], "answers": [{"question": "s3",
        "answer": "Tobias only says what the storm took.", "quote": "the storm had taken the rope"}]});
    tidy(&bench, &packet, &answer).unwrap();
    let pages = pages(&bench);
    let page = titled(&pages, "Why did her brother leave?");
    assert_eq!((page.page.kind.as_str(), page.blocks.len()), ("question", 1));
    assert_eq!(
        page.blocks[0].sources.as_ref().unwrap().len(),
        2,
        "what was asked and what answers it"
    );
}

#[test]
fn a_question_the_reader_never_asked_is_not_passed_off_as_theirs() {
    let bench = session();
    let packet = packet(&bench).unwrap();
    let notes = [
        note("", "The rope", "question", "Who tied the rope?", &["s2"]),
        note("", "Leaving", "question", "What made him go away like that?", &["s3"]),
        note("", "Leaving again", "question", "Why leave?", &["s3"]),
    ];
    let answer = json!({"about": "fiction", "notes": notes});
    assert_eq!(dropped(&packet, &answer), ["tidy_no_such_question"], "it is filed once");
    tidy(&bench, &packet, &answer).unwrap();
    let pages = pages(&bench);
    let (ours, theirs) = (
        &titled(&pages, "The rope").blocks[0],
        &titled(&pages, "Leaving").blocks[0],
    );
    assert_eq!(ours.fields.as_ref().unwrap()["from"], "wordperch");
    assert_eq!(
        (theirs.text.as_str(), &theirs.fields),
        ("Why did her brother leave?", &None)
    );
}
