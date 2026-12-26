use super::super::text::string;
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
            "Mr. Darcy, Mr. Bingley and Miss Bingley",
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
        begun(&read.text, at, 200)
    };
    assert_eq!(quote("must go"), "I must go.");
    assert_eq!(quote("fine evening"), "“It is a fine evening,” said Mr. Bingley.");
    let short = Quote::around(&read.text, (0, 4), 12);
    assert_eq!((short.line.as_str(), short.places(&read)), ("They came…", (7, 16)));
}

#[test]
fn a_quote_too_long_is_cut_between_words_and_never_after_a_title() {
    let long = format!("{}and Mr. Pell waited by the wall.", "The tide went out ".repeat(3));
    let read = passage(&long);
    for limit in 20..long.len() {
        let quote = Quote::around(&read.text, (0, 3), limit);
        let line = &quote.line;
        let said = line.strip_suffix('…').unwrap();
        assert!(long.starts_with(&format!("{said} ")), "{limit}: {line}");
        assert!(!said.ends_with("Mr."), "{limit}: {line}");
        assert_eq!(quote.places(&read), (7, 7 + int(said.len())));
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

fn told(paragraphs: &[&str]) -> Vec<DebriefMoment> {
    let mut start = 0;
    let mut passages = Vec::new();
    for text in paragraphs {
        let mut own = passage(text);
        let length = int(own.text.len());
        (own.start, own.end) = (start, start + length);
        start += length + 2;
        passages.push(own);
    }
    let scope = Scope {
        up_to: Some(1),
        numbered: true,
        passages,
        notes: Vec::new(),
    };
    chapter_debrief(&scope, 1).moments
}

const SEEN: &str =
    "Mr. Bingley smiled. Mr. Darcy smiled. Miss Bingley smiled. Mr. Bingley sat. Mr. Darcy sat. Miss Bingley sat.";

#[test]
fn a_heading_names_only_people_who_are_in_its_quote() {
    let filler = "and the rain came down on the long road to the sea ".repeat(4);
    let long = format!("Mr. Bingley walked home with Mr. Darcy {filler}until they met Miss Bingley.");
    let moments = told(&[SEEN, &long]);
    let together = moments.iter().find(|one| one.kind == "together").unwrap();
    assert_eq!(together.title, "Mr. Bingley and Mr. Darcy");
    assert!(together.quote.ends_with('…'));

    let short = "Mr. Darcy bowed to Miss Bingley.";
    let moments = told(&[SEEN, &long, short]);
    let together = moments.iter().find(|one| one.kind == "together").unwrap();
    assert_eq!(
        (together.title.as_str(), together.quote.as_str()),
        ("Mr. Darcy and Miss Bingley", short)
    );

    for one in moments.iter().filter(|one| one.kind != "note") {
        for name in &one.names {
            assert!(one.quote.contains(name.as_str()), "{}: {}", one.title, one.quote);
        }
    }
}

#[test]
fn the_same_sentence_is_never_shown_twice() {
    let both = "Mr. Bingley bowed to Mr. Darcy.";
    let moments = told(&[both, SEEN, "Mr. Darcy bowed to Miss Bingley."]);
    let places: Vec<i32> = moments.iter().map(|one| one.start).collect();
    let together = moments.iter().find(|one| one.kind == "together").unwrap();
    assert_eq!(together.title, "Mr. Darcy and Miss Bingley");
    assert!(!places.iter().take(2).any(|place| *place == together.start));
}

#[test]
fn a_person_met_late_in_a_long_sentence_is_in_the_quote() {
    let filler = "the rain came down on the long road to the sea and ".repeat(5);
    let long = format!("At last {filler}, by the old gate, there stood Mr. Bingley with a lamp.");
    let moments = told(&[&long, SEEN]);
    let first = moments.first().unwrap();
    assert_eq!(first.title, "First time we meet Mr. Bingley");
    assert!(
        first.quote.ends_with("there stood Mr. Bingley with a lamp."),
        "{}",
        first.quote
    );
    assert_eq!(first.shown.as_deref(), Some(format!("…{}", first.quote).as_str()));
    let from = usize::try_from(first.start).unwrap()..usize::try_from(first.end).unwrap();
    assert_eq!(long.get(from), Some(first.quote.as_str()));
}

#[test]
fn an_opening_in_small_capitals_is_shown_in_the_books_own_spelling() {
    let shown = |line: &str, rest: &str| {
        let read = [passage(line), passage(rest)];
        Quote::around(&read[0].text, (0, 1), 200).shown(&read)
    };
    let common = "It rained as before. The Bennets, Mr. Bennet and Miss Bennet sat. NASA was not told.";
    for (line, said) in [
        ("AS no objection was made", Some("As no objection was made")),
        ("THE Bennets were engaged", Some("The Bennets were engaged")),
        ("MR. BENNET was among them", Some("Mr. Bennet was among them")),
        ("MISS BENNET’S letter arrived", Some("Miss Bennet’s letter arrived")),
        ("NASA sent a letter", None),
        ("I am here", None),
        ("As no objection was made", None),
        ("THE BENNET MISS AS IT", None),
    ] {
        assert_eq!(shown(line, common).as_deref(), said, "{line}");
    }
}

#[test]
fn names_are_listed_as_they_are_read_aloud() {
    assert_eq!(listed(&["Ada"]), "Ada");
    assert_eq!(listed(&["Ada", "Ben"]), "Ada and Ben");
    assert_eq!(listed(&["Ada", "Ben", "Cy"]), "Ada, Ben and Cy");
}
