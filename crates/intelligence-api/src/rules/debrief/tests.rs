use super::*;

const PARTY: &str = "They came from Pemberley. “It is a fine evening,” said Mr. Bingley. Mr. Bingley bowed to Mr. Darcy. \
    Mr. Darcy went to Pemberley, and Mr. Bingley walked with Miss Bingley to Mr. Darcy. Miss Bingley smiled. \
    “I must go.” Miss Bingley left Pemberley.";

fn passage(text: &str) -> Passage {
    let text: Vec<u16> = text.encode_utf16().collect();
    Passage {
        chapter: 1,
        href: "c1.xhtml".to_owned(),
        start: 7,
        end: 7 + int(text.len()),
        text,
    }
}

#[test]
fn a_chapter_is_told_by_its_people_and_each_quote_names_them() {
    let read = passage(PARTY);
    let scope = Scope {
        up_to: Some(1),
        numbered: true,
        passages: vec![read.clone()],
        notes: Vec::new(),
    };
    let debrief = chapter_debrief(&scope, 1);
    assert_eq!(debrief.met, ["Mr. Bingley", "Mr. Darcy", "Miss Bingley"]);
    let told: Vec<(&str, &str)> = debrief
        .moments
        .iter()
        .map(|one| (one.title.as_str(), one.quote.as_str()))
        .collect();
    let expected = [
        (
            "First time we meet Mr. Bingley",
            "“It is a fine evening,” said Mr. Bingley.",
        ),
        ("First time we meet Mr. Darcy", "Mr. Bingley bowed to Mr. Darcy."),
        (
            "Mr. Darcy and Mr. Bingley and Miss Bingley",
            "Mr. Darcy went to Pemberley, and Mr. Bingley walked with Miss Bingley to Mr. Darcy.",
        ),
    ];
    assert_eq!(told, expected);
    for one in &debrief.moments {
        let from = usize::try_from(one.start - read.start).unwrap()..usize::try_from(one.end - read.start).unwrap();
        assert_eq!(string(read.text.get(from).unwrap()), one.quote);
    }
}

#[test]
fn a_quote_loses_only_the_marks_around_all_of_it() {
    let read = passage(PARTY);
    let quote = |words: &str| {
        let at = PARTY.split(words).next().unwrap().encode_utf16().count();
        string(&quoted(&read, at, 200).0)
    };
    assert_eq!(quote("must go"), "I must go.");
    assert_eq!(quote("fine evening"), "“It is a fine evening,” said Mr. Bingley.");
    let (line, start, end) = quoted(&read, 0, 12);
    assert_eq!((string(&line).as_str(), start, end), ("They came…", 7, 16));
}

#[test]
fn a_quote_too_long_is_cut_between_words_and_never_after_a_title() {
    let long = format!("{}and Mr. Pell waited by the wall.", "The tide went out ".repeat(3));
    let read = passage(&long);
    for limit in 20..long.len() {
        let (line, start, end) = quoted(&read, 0, limit);
        let line = string(&line);
        let said = line.strip_suffix('…').unwrap();
        assert!(long.starts_with(&format!("{said} ")), "{limit}: {line}");
        assert!(!said.ends_with("Mr."), "{limit}: {line}");
        assert_eq!((start, end), (7, 7 + int(said.len())));
    }
}

#[test]
fn a_book_stored_in_blocks_is_quoted_in_whole_sentences() {
    let whole = passage(PARTY);
    let told = |passages: Vec<Passage>| {
        let scope = Scope {
            up_to: Some(1),
            numbered: true,
            passages,
            notes: Vec::new(),
        };
        chapter_debrief(&scope, 1)
    };
    let seam = PARTY.split("alked with").next().unwrap().encode_utf16().count();
    let block = |from: usize, to: usize| Passage {
        start: whole.start + int(from),
        end: whole.start + int(to),
        text: whole.text.get(from..to).unwrap().to_vec(),
        ..whole.clone()
    };
    let blocks = vec![block(0, seam), block(seam, whole.text.len())];
    assert_eq!(told(blocks), told(vec![whole.clone()]));
}
