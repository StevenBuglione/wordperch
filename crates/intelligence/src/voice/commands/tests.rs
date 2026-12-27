use super::*;

fn asked(line: &str) -> Asked {
    read(line, "")
}

fn clear(line: &str) -> Command {
    let read = asked(line);
    let Asked::Clearly { command, plays: false } = read else {
        panic!("'{line}' was read as {read:?}");
    };
    command
}

#[test]
fn every_supported_request_is_read_in_english_and_spanish() {
    let back = |passages| Command::Back { passages, bare: false };
    let bare = Command::Back {
        passages: 1,
        bare: true,
    };
    let forward = |passages| Command::Forward { passages };
    let chapter = |number| Command::Chapter(Chapter::Numbered(number));
    for (line, command) in [
        ("Pause.", Command::Pause),
        ("Could you pause the reading, please?", Command::Pause),
        ("Stop reading.", Command::Pause),
        ("Haz una pausa, por favor.", Command::Pause),
        ("Continue.", Command::Continue),
        ("Keep reading.", Command::Continue),
        ("Um, start reading aloud", Command::Continue),
        ("Sigue leyendo.", Command::Continue),
        ("Go back two paragraphs.", back(2)),
        ("Back 3 passages", back(3)),
        ("Go back a paragraph", back(1)),
        ("Retrocede dos párrafos.", back(2)),
        ("Go back.", bare.clone()),
        ("Vuelve atrás", bare),
        ("Skip ahead three paragraphs, please.", forward(3)),
        ("Skip this paragraph", forward(1)),
        ("Avanza cuatro pasajes", forward(4)),
        ("Go to chapter three.", chapter(3)),
        ("Okay, now go back to Chapter 12.", chapter(12)),
        ("Take me to chapter twenty-one", chapter(21)),
        ("Go to the fourth chapter", chapter(4)),
        ("Ve al capítulo treinta y dos", chapter(32)),
        ("Llévame al tercer capítulo", chapter(3)),
        ("Next chapter", Command::Chapter(Chapter::Next)),
        ("Pasa al siguiente capítulo", Command::Chapter(Chapter::Next)),
        ("Go to the previous chapter.", Command::Chapter(Chapter::Previous)),
        ("Vuelve al capítulo anterior", Command::Chapter(Chapter::Previous)),
        ("Go to the beginning of this chapter", Command::Chapter(Chapter::Start)),
        ("Take me back to where I was.", Command::Return),
        ("Go back to my place", Command::Return),
        ("Vuelve a donde estaba.", Command::Return),
        ("Please bookmark this page.", Command::Bookmark),
        ("Add a bookmark here", Command::Bookmark),
        ("Pon un marcador aquí.", Command::Bookmark),
        ("Undo that.", Command::Undo(None)),
        ("Deshazlo", Command::Undo(None)),
        ("Undo the note", Command::Undo(Some(Kept::Note))),
        ("Borra ese marcador", Command::Undo(Some(Kept::Bookmark))),
    ] {
        assert_eq!(clear(line), command, "{line}");
        let name = command.name();
        assert!(command.agrees(name), "{name}");
    }
}

#[test]
fn a_note_keeps_the_readers_own_words() {
    for (line, words) in [
        (
            "Note that Mara, not Jory, keeps the key!",
            "Mara, not Jory, keeps the key!",
        ),
        ("Please note that Ángel's  letter is fake.", "Ángel's  letter is fake."),
        ("Make a note saying: check this…", "check this…"),
        ("Note: the bell rings twice", "the bell rings twice"),
        ("Anota que el faro está vacío.", "el faro está vacío."),
        ("Añade una nota: volver aquí", "volver aquí"),
    ] {
        assert_eq!(clear(line), Command::Note(words.into()), "{line}");
    }
    for line in ["Note that", "Make a note.", "Note that…", "Anota que"] {
        assert_eq!(asked(line), Asked::Unclearly(Unclear::Words), "{line}");
    }
}

#[test]
fn playing_starts_only_when_the_reader_adds_it() {
    let there = |plays| Asked::Clearly {
        command: Command::Chapter(Chapter::Numbered(2)),
        plays,
    };
    assert_eq!(asked("Go to chapter two"), there(false));
    assert_eq!(asked("Go to chapter two and start reading."), there(true));
    assert_eq!(asked("Ve al capítulo dos y sigue leyendo"), there(true));
    assert_eq!(asked("Bookmark this and play"), Asked::Unclearly(Unclear::Action));
}

#[test]
fn a_refused_request_is_no_request() {
    for line in [
        "Don't bookmark this yet.",
        "Do not go back",
        "Never pause the reading",
        "Don't note that Mara lied",
        "Go to chapter three. No, wait.",
        "No vayas al capítulo dos",
    ] {
        assert_eq!(asked(line), Asked::Declined, "{line}");
    }
}

#[test]
fn an_incomplete_or_mixed_request_needs_a_question() {
    for (line, proposed, unclear) in [
        ("Go to chapter", "chapter", Unclear::Chapter),
        ("Go to the chapter about the storm", "chapter", Unclear::Chapter),
        ("Go back two", "back", Unclear::Action),
        ("Go to chapter three—", "chapter", Unclear::Action),
        ("Go back ten minutes", "back", Unclear::Action),
        ("Go back five hundred paragraphs", "back", Unclear::Action),
        ("Go back 99 paragraphs", "back", Unclear::Action),
        ("Bookmark this and go back", "bookmark", Unclear::Passage),
        ("Bookmark the last chapter", "bookmark", Unclear::Passage),
        ("Add a note to chapter five that Mara lied", "note", Unclear::Passage),
        ("What does the key open?", "forward", Unclear::Action),
        ("The passage says go to chapter nine", "chapter", Unclear::Chapter),
        ("Delete my account", "undo", Unclear::Action),
        ("", "pause", Unclear::Action),
    ] {
        assert_eq!(read(line, proposed), Asked::Unclearly(unclear), "{line}");
    }
}

#[test]
fn what_the_agent_proposes_has_to_agree_with_the_words() {
    assert!(clear("Take me back to where I was").agrees("back"));
    assert!(clear("Go back to chapter two").agrees("back"));
    assert!(clear("Undo that").agrees("return"));
    for (line, proposed) in [
        ("Go back two paragraphs", "forward"),
        ("Go back two paragraphs", "bookmark"),
        ("Bookmark this", "note"),
        ("Pause", "continue"),
        ("Note that Mara left", "bookmark"),
    ] {
        assert!(!clear(line).agrees(proposed), "{line}: {proposed}");
    }
}

#[test]
fn yes_and_no_answer_a_question_and_nothing_else_does() {
    for line in [
        "Yes.",
        "Yes, please save it",
        "Okay",
        "Save it!",
        "Sí",
        "Guárdala",
        "Go ahead",
    ] {
        assert_eq!(agreed(line), Some(true), "{line}");
    }
    for line in [
        "No.",
        "No, don't save it",
        "Cancel",
        "Never mind",
        "Don't",
        "Cancela",
        "No la guardes",
    ] {
        assert_eq!(agreed(line), Some(false), "{line}");
    }
    for line in [
        "Yes but change it",
        "Who is Mara?",
        "",
        "Is it okay?",
        "Save the chapter",
    ] {
        assert_eq!(agreed(line), None, "{line}");
    }
}

#[test]
fn a_chapter_heading_gives_its_number() {
    for (text, number) in [
        ("Chapter 3\nThe Storm", Some(3)),
        ("CHAPTER TWENTY-ONE", Some(21)),
        ("Chapter XIV. A Letter", Some(14)),
        ("Capítulo primero", Some(1)),
        ("The Storm", None),
        ("Chapter", None),
    ] {
        assert_eq!(heading_number(text), number, "{text}");
    }
}

fn judged(line: &str, wanted: &Command) -> Judged {
    judge(line, wanted, false)
}

fn chapter(number: u32) -> Command {
    Command::Chapter(Chapter::Numbered(number))
}

const fn back(passages: u32) -> Command {
    Command::Back { passages, bare: false }
}

const fn sure(command: Command) -> Judged {
    Judged::Asked {
        command,
        plays: false,
        sure: true,
    }
}

const fn asks_first(command: Command) -> Judged {
    Judged::Asked {
        command,
        plays: false,
        sure: false,
    }
}

#[test]
fn an_agent_may_act_on_a_request_in_the_readers_own_way_of_saying_it() {
    for (line, wanted) in [
        (
            "I lost my spot. Could you take me back to where I was before?",
            Command::Return,
        ),
        ("I lost my spot, could you scoot back two paragraphs?", back(2)),
        ("Put me back where I was before that, would you?", Command::Return),
        ("Scoot back a couple of paragraphs for me", back(2)),
        ("Hmm, rewind three paragraphs or so", back(3)),
        ("Can you jump ahead to chapter 5 and bookmark it?", chapter(5)),
        ("Can you jump ahead to chapter 5 and bookmark it?", Command::Bookmark),
        (
            "I don't remember who that is. Go back to the start of chapter two please",
            chapter(2),
        ),
        ("No, take me to chapter four", chapter(4)),
        ("Okay great, put a marker on this page", Command::Bookmark),
        ("Stop the narration for a minute", Command::Pause),
        ("Start reading to me from here", Command::Continue),
        ("Scrap that last note", Command::Undo(Some(Kept::Note))),
        ("Llévame otra vez a la parte del capítulo tres", chapter(3)),
        ("Quita esa última nota que hice", Command::Undo(Some(Kept::Note))),
    ] {
        assert_eq!(judged(line, &wanted), sure(wanted), "{line}");
    }
}

#[test]
fn an_agent_never_acts_on_talk_questions_or_a_refusal() {
    for line in [
        "What happens in chapter 5?",
        "Why did Jory go back to chapter two",
        "Who told Mara to go back?",
        "Tell me about this passage",
        "I think Mara should go back to chapter 5",
        "When we go back to chapter 5, who is there?",
        "Do not, under any circumstances, go to chapter 5",
        "Go to chapter 5. No, wait.",
        "Take me to chapter 5, actually don't",
        "Mara would go back to chapter 5, would she?",
        "Is there a chapter 5?",
        "If I say so, go back to chapter 5?",
        "Mara asked, could Jory go back to chapter 5?",
        "",
    ] {
        for wanted in [
            chapter(5),
            back(1),
            Command::Bookmark,
            Command::Continue,
            Command::Return,
        ] {
            assert_eq!(judged(line, &wanted), Judged::NotAsked, "{line}: {wanted:?}");
        }
    }
    assert_eq!(
        judged("Take me to chapter—", &chapter(5)),
        Judged::Unclear(Unclear::Action)
    );
}

#[test]
fn the_readers_words_win_over_the_agents() {
    assert_eq!(judged("Go to chapter three", &chapter(9)), sure(chapter(3)));
    assert_eq!(judged("Go forward two paragraphs", &back(2)), Judged::NotAsked);
    assert_eq!(
        judged("Bookmark this", &Command::Note("Bookmark this".into())),
        Judged::NotAsked
    );
    let bare = Command::Back {
        passages: 1,
        bare: true,
    };
    assert_eq!(judged("Go back", &Command::Return), sure(bare), "still either one");
}

#[test]
fn a_target_the_reader_did_not_name_is_asked_about_first() {
    assert_eq!(
        judged("Take me to the chapter with the storm", &chapter(2)),
        asks_first(chapter(2))
    );
    assert_eq!(
        judged("Go to the third chapter from the end of part one", &chapter(7)),
        asks_first(chapter(7))
    );
    assert_eq!(judged("Go back quite a lot", &back(40)), asks_first(back(40)));
    assert_eq!(judged("Yes please", &chapter(2)), asks_first(chapter(2)));
    assert_eq!(judged("Yes", &Command::Bookmark), asks_first(Command::Bookmark));
    assert_eq!(judged("No thanks", &chapter(2)), Judged::NotAsked);
}

#[test]
fn reading_aloud_follows_a_move_only_when_the_reader_said_so() {
    let play = |line| judge(line, &chapter(5), true);
    let moves = |plays| Judged::Asked {
        command: chapter(5),
        plays,
        sure: true,
    };
    assert_eq!(play("Could you jump over to chapter 5 for me?"), moves(false));
    assert_eq!(
        play("Could you jump over to chapter 5 and start reading to me?"),
        moves(true)
    );
}

#[test]
fn a_note_from_an_agent_holds_only_the_readers_words() {
    let note = |line: &str, words: &str| judged(line, &Command::Note(words.into()));
    assert_eq!(
        note(
            "Remember for me: Jory does not have the key.",
            "jory does not have the key"
        ),
        sure(Command::Note("Jory does not have the key".into())),
    );
    assert_eq!(
        note("Note that the bell rings twice", "The bell rings three times"),
        sure(Command::Note("the bell rings twice".into())),
    );
    for (line, words) in [
        ("Write down what Mara is hiding", "Mara is hiding the lantern"),
        ("Who keeps the key?", "keeps the key"),
        ("Don't write down Jory lied", "Jory lied"),
        ("Jory lied", "Jory lied"),
    ] {
        assert_eq!(note(line, words), Judged::NotAsked, "{line}");
    }
    assert_eq!(note("Make a note", "Mara"), Judged::Unclear(Unclear::Words));
}

#[test]
fn an_agents_place_in_the_list_never_stands_in_for_a_number_the_reader_said() {
    let listed = Command::Chapter(Chapter::Listed(5));
    let numbered = |number| sure(chapter(number));
    for (line, wanted) in [
        ("Could you jump over to chapter five for me?", numbered(5)),
        ("Would you open the fifth chapter for me now?", numbered(5)),
        ("¿Me llevas ahora? Abre el capítulo cinco para mí", numbered(5)),
    ] {
        assert_eq!(judged(line, &listed), wanted, "{line}");
    }
    for line in [
        "Open the chapter where five ships burn",
        "Open the chapter a sailor tells",
    ] {
        let described = Judged::Asked {
            command: listed.clone(),
            plays: false,
            sure: false,
        };
        assert_eq!(judged(line, &listed), described, "{line}");
    }
}
