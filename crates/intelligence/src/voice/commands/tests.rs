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
