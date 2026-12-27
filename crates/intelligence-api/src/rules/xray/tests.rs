use super::*;
use crate::rules::text::string;

fn passage(chapter: i32, href: &str, start: i32, end: i32, text: &str) -> Passage {
    Passage {
        chapter,
        href: href.to_owned(),
        start,
        end,
        text: text.encode_utf16().collect(),
    }
}

fn passages() -> Vec<Passage> {
    vec![
        passage(
            1,
            "c1.xhtml",
            0,
            120,
            "Wren Hale kept the lantern at Saltmere. Every night Wren climbed the stair while the harbour slept. Wren listened for the bell.",
        ),
        passage(
            1,
            "c1.xhtml",
            121,
            220,
            "Old Tobias Finch watched her from the quay. Tobias had kept the light before her.",
        ),
        passage(
            2,
            "c2.xhtml",
            0,
            100,
            "A storm came in from Greyhaven. Wren and Tobias carried oil up the stair together.",
        ),
        passage(
            2,
            "c2.xhtml",
            101,
            200,
            "In Saltmere the boats stayed in. The night was long, and the lantern held.",
        ),
        passage(
            3,
            "c3.xhtml",
            0,
            110,
            "Tobias Finch told Wren about the ships lost off Greyhaven. Wren listened, and said nothing. Every morning Wren slept.",
        ),
        passage(
            3,
            "c3.xhtml",
            111,
            190,
            "By morning Wren Hale had made up her mind to stay in Saltmere.",
        ),
    ]
}

#[test]
fn search_finds_only_people_met_so_far() {
    let scope = Scope {
        up_to: Some(3),
        numbered: true,
        passages: passages(),
        notes: Vec::new(),
    };
    let wren = people_matching(&scope, "wren", "b1", "The Lantern");
    assert_eq!(wren.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Wren"]);
    assert_eq!((wren[0].mentions, wren[0].first_chapter), (8, 1));
    assert_eq!(
        (wren[0].book_id.as_str(), wren[0].book_title.as_str()),
        ("b1", "The Lantern")
    );
    assert_eq!(people_matching(&scope, "Morrow", "b1", "The Lantern"), []);
    let mut further = scope.passages.clone();
    further.push(passage(
        4,
        "c4.xhtml",
        0,
        120,
        "Captain Morrow came ashore at Saltmere. Morrow asked for Wren, and Wren told Morrow to wait. Morrow sat down. Morrow slept.",
    ));
    let further = Scope {
        up_to: Some(4),
        numbered: true,
        passages: further,
        notes: Vec::new(),
    };
    let morrow = people_matching(&further, "morrow", "b1", "The Lantern");
    assert!(!morrow.is_empty() && morrow.iter().all(|p| p.name.ends_with("Morrow")));
    assert_eq!(people_matching(&Scope::default(), "wren", "b1", "The Lantern"), []);
}

const PARTY: &str = "Mr. Bingley came in with Miss Bingley. Miss Bingley smiled at Mr. Darcy, and Mr. Darcy bowed.\n\
    “It is a fine evening,” said Mr. Bingley.\n\
    “It is a dull one,” said Miss Bingley.\n\
    “It is certainly warm,” said Mr. Darcy.\n\
    Darcy walked to the window, and spoke of Pemberley to Mrs. Long and Mrs. Hill.\n\
    Elizabeth’s sister had gone home. Elizabeth laughed at Darcy, and then Elizabeth thought of her sister.\n\
    “You are severe,” said Elizabeth.\n\
    Mr. Bingley and Miss Bingley went away from Pemberley. All of Pemberley was dark when Elizabeth left.\n\
    Natural Selection acts slowly. Natural Selection is slow, and Natural Selection is sure.";

fn party(up_to: i32) -> Scope {
    let later =
        "Elizabeth married Mr. Darcy, and Mr. Wickham came to see them. Mr. Wickham bowed, and Mr. Wickham left.";
    let chapters = [(1, PARTY), (2, later)];
    let read = chapters.into_iter().filter(|(chapter, _)| *chapter <= up_to);
    Scope {
        up_to: Some(up_to),
        numbered: true,
        passages: read
            .map(|(chapter, text)| {
                let end = i32::try_from(text.encode_utf16().count()).unwrap();
                passage(chapter, &format!("c{chapter}.xhtml"), 0, end, text)
            })
            .collect(),
        notes: Vec::new(),
    }
}

fn named(up_to: i32, kind: &str) -> Vec<(String, i32)> {
    let index = xray_index(&party(up_to), "book", None, None, None).unwrap();
    let entries = index.entries.into_iter().filter(|entry| entry.kind == kind);
    let mut named: Vec<(String, i32)> = entries.map(|entry| (entry.name, entry.total)).collect();
    named.sort();
    named
}

#[test]
fn people_who_share_a_name_are_kept_apart_and_nothing_else_is_a_person() {
    let expected = [
        ("Elizabeth", 5),
        ("Miss Bingley", 4),
        ("Mr. Bingley", 3),
        ("Mr. Darcy", 5),
    ];
    assert_eq!(
        named(1, "person"),
        expected.map(|(name, total)| (name.to_owned(), total))
    );
    assert!(named(1, "place").iter().all(|(name, _)| !name.contains("Bingley")));
}

#[test]
fn nobody_from_further_on_is_named() {
    let met = |up_to| named(up_to, "person").iter().any(|(name, _)| name == "Mr. Wickham");
    assert_eq!((met(1), met(2)), (false, true));
    assert_eq!(xray_person(&party(1), "Mr. Wickham").total, 0);
}

#[test]
fn a_name_an_older_app_asks_for_finds_the_same_person() {
    for asked in ["Mr. Darcy", "Darcy"] {
        let person = xray_person(&party(1), asked);
        assert_eq!((person.name.as_str(), person.total), ("Mr. Darcy", 5), "{asked}");
    }
    assert_eq!(xray_person(&party(1), "Natural Selection").total, 0);
}

#[test]
fn every_moment_is_a_whole_sentence_found_at_its_place() {
    let scope = party(2);
    let names = named(2, "person").into_iter().chain(named(2, "place"));
    for (name, _) in names {
        let person = xray_person(&scope, &name);
        for moment in &person.moments {
            let read = scope.passages.iter().find(|one| one.href == moment.href).unwrap();
            let (from, to) = (
                usize::try_from(moment.start).unwrap(),
                usize::try_from(moment.end).unwrap(),
            );
            assert_eq!(string(&read.text[from..to]), moment.quote);
            assert!(
                !moment.quote.ends_with("Mr.") && !moment.quote.ends_with("Mrs."),
                "{}",
                moment.quote
            );
        }
        let known: Vec<String> = [named(2, "person"), named(2, "place")]
            .concat()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert!(person.connections.iter().all(|link| known.contains(&link.name)));
    }
    assert_eq!(xray_person(&scope, "Elizabeth").moments.len(), 2);
}

#[test]
fn a_captain_is_never_a_place() {
    let text = "They had heard of Captain Carter. She went to Captain Carter. They wrote to Captain Carter. \
        They lived in Meryton. She walked to Meryton. He rode from Meryton. They met in Queen Street. \
        He walked to Queen Street. It was in Queen Street.";
    let end = i32::try_from(text.encode_utf16().count()).unwrap();
    let scope = Scope {
        up_to: Some(1),
        numbered: true,
        passages: vec![passage(1, "c1.xhtml", 0, end, text)],
        notes: Vec::new(),
    };
    let index = xray_index(&scope, "book", None, None, None).unwrap();
    let names: Vec<&str> = index.entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["Meryton", "Queen Street"]);
}

#[test]
fn a_part_without_a_number_is_never_called_a_chapter() {
    let end = i32::try_from(PARTY.encode_utf16().count()).unwrap();
    let part = |chapter: i32, href: &str| passage(chapter, href, 0, end, PARTY);
    let mut scope = Scope {
        up_to: Some(2),
        numbered: true,
        passages: vec![part(0, "a"), part(1, "b"), part(-1, "c"), part(2, "d")],
        notes: Vec::new(),
    };
    let index = xray_index(&scope, "book", None, None, None).unwrap();
    assert!(
        index.entries.len() > 2 && index.entries.iter().all(|entry| entry.first_chapter == 1),
        "{index:?}"
    );
    let page = xray_person(&scope, "Elizabeth");
    let same = |counts: &[i32]| matches!(counts, [first, second] if first == second && *first > 0);
    assert!(page.first_chapter.is_none() && same(&page.chapters), "{page:?}");
    let moments = page.moments.iter().map(|one| (one.chapter, one.href.as_str()));
    assert_eq!(moments.collect::<Vec<_>>(), [(0, "a"), (1, "b"), (0, "c"), (2, "d")]);
    scope.numbered = false;
    assert_eq!(xray_person(&scope, "Elizabeth").first_chapter, None);
    let index = xray_index(&scope, "book", None, None, None).unwrap();
    assert!(
        index.entries.len() > 2 && index.entries.iter().all(|entry| entry.first_chapter == 0),
        "{index:?}"
    );
    let found = people_matching(&scope, "Elizabeth", "b1", "The Party");
    assert!(
        !found.is_empty() && found.iter().all(|person| person.first_chapter == 0),
        "{found:?}"
    );
}

#[test]
fn chapters_that_share_a_file_are_told_apart() {
    let end = i32::try_from(PARTY.encode_utf16().count()).unwrap();
    let scope = Scope {
        up_to: Some(2),
        numbered: true,
        passages: vec![
            passage(1, "a", 0, end, PARTY),
            passage(2, "a", end + 1, 2 * end + 1, PARTY),
        ],
        notes: Vec::new(),
    };
    let page = xray_person(&scope, "Elizabeth");
    assert!(
        page.chapters.len() == 2 && page.chapters[0] == page.chapters[1],
        "{page:?}"
    );
    let count = |which, from| {
        let index = xray_index(&scope, which, Some("a"), Some(from), Some(from + 10)).unwrap();
        let found = index.entries.into_iter().find(|entry| entry.name == "Elizabeth");
        (index.chapter, found.map(|entry| (entry.mentions, entry.total)))
    };
    let (_, whole) = count("book", 0);
    let half = whole.map(|(all, _)| (all / 2, all));
    assert_eq!(count("chapter", 5), (Some(1), half));
    assert_eq!(count("chapter", end + 5), (Some(2), half));
}

#[test]
fn a_name_before_the_page_is_not_on_it_when_the_stored_text_cuts_the_paragraph() {
    let parts = [
        "They walked along the shore to Pemberley, and slept at Pemberley",
        "until the rain had stopped, and then left Pemberley for good.",
    ];
    let mut start = 0;
    let stored = parts.map(|text| {
        let end = start + i32::try_from(text.len()).unwrap();
        let own = passage(1, "c1.xhtml", start, end, text);
        start = end + 1;
        own
    });
    let second = stored[1].start;
    let scope = Scope {
        up_to: Some(1),
        numbered: true,
        passages: stored.into(),
        notes: Vec::new(),
    };
    let on = |from, to| {
        let index = xray_index(&scope, "page", Some("c1.xhtml"), Some(from), Some(to)).unwrap();
        let entries = index.entries.into_iter();
        entries
            .map(|entry| (entry.name, entry.mentions, entry.total))
            .collect::<Vec<_>>()
    };
    let pemberley = |mentions| vec![("Pemberley".to_owned(), mentions, 3)];
    assert_eq!(on(second + 5, second + 60), pemberley(1));
    assert_eq!(on(0, 40), pemberley(2));
    assert_eq!(on(0, second + 60), pemberley(3));
}

fn listed_in(text: &str) -> Vec<(String, &'static str)> {
    let end = i32::try_from(text.encode_utf16().count()).unwrap();
    let scope = Scope {
        up_to: Some(1),
        numbered: true,
        passages: vec![passage(1, "c1.xhtml", 0, end, text)],
        notes: Vec::new(),
    };
    let index = xray_index(&scope, "book", None, None, None).unwrap();
    let mut listed: Vec<(String, &str)> = index.entries.into_iter().map(|one| (one.name, one.kind)).collect();
    listed.sort();
    listed
}

fn places_in(text: &str) -> Vec<String> {
    let listed = listed_in(text).into_iter();
    listed
        .filter(|(_, kind)| *kind == "place")
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn an_author_the_book_mentions_in_passing_is_not_a_place() {
    let text = "She had the essays of Addison by heart. There was more sense in Addison than in a sermon. \
        He had taken the thought from Addison. They compared him to Addison. The best of Addison was read aloud.\n\
        A passage in Swift made them laugh. He had borrowed it from Swift. The wit of Swift was not to her taste. \
        She preferred the tales to Swift. They left Swift on the shelf.";
    assert_eq!(listed_in(text), []);
}

#[test]
fn names_that_only_stand_in_lists_are_left_out() {
    let text = "He spoke of Addison, Swift, and Pope. She had heard of Pope, Addison and Swift. \
        They read from Swift, Pope, and Addison. A shelf of Addison and Swift stood by the door. \
        He turned to Pope or Addison. She turned to Swift and Pope.\n\
        They dreamed of Corby, Selwick, and Thorne. He had letters from Selwick, Thorne and Corby. \
        She thought of Thorne, Corby and Selwick.";
    assert_eq!(listed_in(text), []);
}

#[test]
fn someone_who_is_only_visited_and_looked_at_is_not_a_place() {
    let text = "She went to Carter for advice. They looked at Carter. He had heard it from Carter. \
        They wrote to Carter. A cousin of Carter came by. He walked to Carter with the letter.";
    assert_eq!(places_in(text), Vec::<String>::new());
}

#[test]
fn a_name_the_book_gives_no_sign_for_is_left_out() {
    let text = "He thought of Selwick. She dreamed of Selwick. They were fond of Selwick. He had left Selwick. \
        It was in Dactylis that he saw it. She saw the same in Dactylis. There is no trace of it in Dactylis.";
    assert_eq!(listed_in(text), []);
}

#[test]
fn a_town_stays_a_place_beside_a_list_of_authors() {
    let text = "They lived in Selwick. The road to Selwick was long. She read the essays of Addison in Selwick. \
        Selwick was asleep. He spoke of Addison, Swift, and Pope. She knew the streets of Selwick. \
        They passed through Corby, came from Corby and slept near Corby.\n\
        They dreamed of Selwick, Corby, and Thorne. He had a letter from Addison. She was fond of Addison.";
    assert_eq!(places_in(text), ["Corby", "Selwick"]);
}

#[test]
fn an_author_who_is_quoted_is_not_a_place_after_a_visit() {
    let text = "He went to Addison in the spring. He came from Addison with a book. They stayed near Addison. \
        Addison writes that it rained. Addison says so twice.";
    assert_eq!(places_in(text), Vec::<String>::new());
}

#[test]
fn a_town_whose_people_speak_is_still_a_place() {
    let text = "They had come from Selwick. Nobody in Selwick asked about them. A man near Selwick said it would rain.";
    assert_eq!(places_in(text), ["Selwick"]);
}
