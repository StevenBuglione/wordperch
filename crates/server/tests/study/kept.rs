use crate::*;

#[test]
fn a_finished_round_keeps_its_grades_on_its_tickets() {
    let ops = Operations::default();
    let quiz = StudyRequest {
        mode: "quiz".into(),
        ..recap()
    };
    ops.prepare(("ann", "s1"), "b1", &quiz, &plan("p"), 100).unwrap();
    let ticket = ops.lookup(("ann", "s1"), OP, None, None, 100).unwrap().unwrap();
    assert!(ticket.acquire("p", false, 100).unwrap());
    let round = page(json!({"mode": "quiz", "session": "r1"}));
    ticket.publish(100, || Ok(round.clone())).unwrap();
    let mut done = round.clone();
    done.results = vec![];
    ops.finish_quiz("ann", "b1", "e1", &done, 100);
    assert_eq!(ticket.final_grades(), None, "a round with no questions keeps nothing");
    let graded = page(json!({
        "mode": "progress", "upTo": 1, "session": "r1", "results": [true],
        "sources": [{"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}],
        "questions": [{"kind": "Recall", "prompt": "Who rose?", "options": ["Mara"], "correct": [0], "source": 0, "why": "Mara rose"}]
    }));
    ops.finish_quiz("ann", "b1", "e1", &graded, 100);
    assert_eq!(ticket.final_grades(), Some(vec![true]));
    assert_eq!(
        ops.seal(&["a"]),
        wordperch_intelligence::assistant::offer::seal(&["a"]),
        "tickets and X-Ray's offers share one key"
    );
    assert_eq!(ops.seal(&["a"]), ops.seal(&["a"]));
}

#[test]
fn the_quiz_record_is_kept_and_completing_it_is_an_event() {
    let (_dir, store) = store();
    store
        .write(|tx| {
            assert_eq!(kept::load(tx, "ann", "b1", "e1")?, StudyHistory::default());
            let history = StudyHistory {
                revision: 3,
                last_session: Some("r1".into()),
                ..StudyHistory::default()
            };
            kept::save(tx, "ann", "b1", "e1", &history)?;
            assert_eq!(kept::load(tx, "ann", "b1", "e1")?, history);
            assert_eq!(kept::load(tx, "ann", "b1", "other")?, StudyHistory::default());
            let state: String = tx.query_row("SELECT state FROM reader_study", [], |r| r.get(0))?;
            assert_eq!(state, r#"{"revision":3,"lastSession":"r1"}"#);
            tx.execute(
                "INSERT INTO automation(id, principal_id, target, label, events, config, created_at, updated_at)
                 VALUES('a1','ann','markdown','Quiz','[\"quiz.completed\"]','{}',1,1)",
                [],
            )?;
            let round = page(json!({"mode": "progress", "results": [true, false]}));
            kept::quiz_completed::<Domains>(tx, "ann", "r1", "b1", &round, 9)?;
            kept::quiz_completed::<Domains>(tx, "ann", "r1", "b1", &round, 10)?;
            let (kind, data, count): (String, String, i64) = tx.query_row(
                "SELECT kind, data, (SELECT count(*) FROM automation_event) FROM automation_event",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            assert_eq!((kind.as_str(), count), ("quiz.completed", 1), "one event per round");
            assert_eq!(data, r#"{"correct":1,"total":0}"#);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_paragraph_is_kept_once_as_a_note_or_a_card() {
    let (_dir, store) = store();
    let explained = page(json!({
        "mode": "explain", "upTo": 1,
        "sources": [{"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}],
        "blocks": [{"kind": "Meaning", "sources": [0], "text": "She wakes early.", "ai": true},
                   {"kind": "Meaning", "sources": [0], "text": "From the passage.", "ai": false}]
    }));
    let at = kept::Kept {
        reader: "ann",
        book: "b1",
        edition: "e1",
        language: Language::English,
    };
    let save = |block: i32, format: &str| Save {
        operation_id: OP.into(),
        block,
        format: format.into(),
    };
    store
        .write(|tx| {
            let note = kept::save_paragraph::<Domains>(tx, &at, &explained, &save(0, "note"), None, 5)?;
            let body: String = tx.query_row("SELECT body FROM reader_note WHERE id=?", [&note], |r| r.get(0))?;
            assert_eq!(body, "She wakes early.\n\n#explanation");
            assert_eq!(
                kept::save_paragraph::<Domains>(tx, &at, &explained, &save(0, "note"), None, 6)?,
                note,
                "the same note"
            );
            assert_eq!(
                kept::save_paragraph::<Domains>(tx, &at, &explained, &save(0, "note"), Some(&note), 6)?,
                note
            );
            let card = kept::save_paragraph::<Domains>(tx, &at, &explained, &save(0, "card"), None, 7)?;
            let body: String = tx.query_row("SELECT body FROM reader_note WHERE id=?", [&card], |r| r.get(0))?;
            assert_eq!(
                body,
                "What does this passage mean?\n“Mara rose”\n\nShe wakes early.\n\n#flashcard"
            );
            for refused in [save(1, "note"), save(0, "pdf"), save(7, "note"), save(-1, "note")] {
                assert!(stale(kept::save_paragraph::<Domains>(
                    tx, &at, &explained, &refused, None, 8
                )));
            }
            let moved = kept::Kept { edition: "e2", ..at };
            assert!(stale(kept::save_paragraph::<Domains>(
                tx,
                &moved,
                &explained,
                &save(0, "note"),
                None,
                8
            )));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_kept_paragraph_is_titled_in_the_readers_language_and_an_earlier_one_keeps_its_words() {
    let (_dir, store) = store();
    let recap = page(json!({
        "mode": "recap", "upTo": 1, "person": "Mara",
        "sources": [{"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}],
        "blocks": [{"kind": "Meaning", "sources": [0], "text": "She wakes early.", "ai": true}]
    }));
    let english = kept::Kept {
        reader: "ann",
        book: "b1",
        edition: "e1",
        language: Language::English,
    };
    let spanish = kept::Kept {
        language: Language::Spanish,
        ..english
    };
    let save = |format: &str| Save {
        operation_id: OP.into(),
        block: 0,
        format: format.into(),
    };
    store
        .write(|tx| {
            let body = |id: &str| {
                tx.query_row("SELECT body FROM reader_note WHERE id=?", [id], |r| {
                    r.get::<_, String>(0)
                })
            };
            let note = kept::save_paragraph::<Domains>(tx, &spanish, &recap, &save("note"), None, 5)?;
            let title = body(&note)?;
            assert!(title.starts_with("She wakes early.\n\nResumen de"), "{title}");
            assert!(title.ends_with(", siguiendo a Mara\n\n#recap"), "{title}");
            let card = kept::save_paragraph::<Domains>(tx, &english, &recap, &save("card"), None, 6)?;
            let again = kept::save_paragraph::<Domains>(tx, &spanish, &recap, &save("card"), None, 7)?;
            assert_eq!(again, card, "one card, whatever the language is now");
            assert!(body(&card)?.starts_with("What does this passage mean?"));
            Ok::<_, Error>(())
        })
        .unwrap();
}
