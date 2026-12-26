use std::collections::HashMap;

use serde_json::{Value, json};
use wordperch_core::reading::units;
use wordperch_core::utf16;

use super::*;
use crate::rules::ahead::{Ahead, Met};
use crate::rules::numbers::tests::by_openings;
use crate::rules::scope::ask_scope;
use crate::rules::text::int;

const FILLER: &str = "The rain went on over the roofs and nobody in the street looked up at the sky. ";
const TOLD: [[&str; 3]; 4] = [
    [
        "Mr. Bennet and Mrs. Bennet had five daughters, and Jane was the eldest.",
        "Mr. Darcy would not dance 🦉 with Elizabeth at the ball in Meryton.",
        "Wickham told Elizabeth that Mr. Darcy had wronged him.",
    ],
    [
        "Mr. Collins came to stay, and he asked Elizabeth to marry him.",
        "Elizabeth said no, and her mother was “très fâchée” for 3 days.",
        "Mr. Collins walked with Charlotte Lucas every morning.",
    ],
    [
        "Charlotte Lucas told Elizabeth that she had accepted Mr. Collins.",
        "Elizabeth sat with her mother and sisters, and said nothing of it.",
        "Then Sir William Lucas came in to announce it.",
    ],
    [
        "Mrs. Collins welcomed Elizabeth at Hunsford.",
        "Colonel Fitzwilliam came to call.",
        "Lydia ran away with Wickham.",
    ],
];

type Check<T> = fn(&Value, &[Passage], &Scope, (&Ahead, &Met)) -> Option<T>;

struct Book {
    sections: Vec<(String, String)>,
    texts: Texts,
}

fn book() -> Book {
    let names = ["The Ball", "The Cousin", "A Secret", "The Visit"];
    let sections: Vec<(String, String)> = (0..4)
        .map(|chapter| {
            let lines = TOLD[chapter].map(|line| format!("{line} {}", FILLER.repeat(5)));
            let text = format!("Chapter {}: {}\n{}", chapter + 1, names[chapter], lines.join("\n"));
            (format!("c{}.xhtml", chapter + 1), text)
        })
        .collect();
    let texts = sections
        .iter()
        .map(|(href, text)| (href.clone(), units(text)))
        .collect();
    Book { sections, texts }
}

impl Book {
    fn after(&self, chapter: usize, words: &str) -> (String, i32) {
        let (href, text) = &self.sections[chapter - 1];
        let end = text.find(words).unwrap() + words.len();
        (href.clone(), i32::try_from(utf16::utf16_len(&text[..end])).unwrap())
    }

    fn scope(&self, chapter: usize, words: &str, notes: &[Note]) -> Scope {
        let (href, offset) = self.after(chapter, words);
        ask_scope(&self.sections, &HashMap::new(), Some((&href, offset)), notes).unwrap()
    }

    fn note(&self, id: &str, (chapter, words): (usize, &str), body: &str) -> Note {
        let (href, end) = self.after(chapter, words);
        Note {
            id: id.into(),
            href,
            start: end - i32::try_from(utf16::utf16_len(words)).unwrap(),
            end,
            quote: words.into(),
            body: body.into(),
            chapter: None,
            placement: None,
        }
    }

    fn judged(&self, limit: &Scope, answer: &Value) -> Option<Told<Spot>> {
        self.checked(limit, answer, told)
    }

    fn asked(&self, limit: &Scope, answer: &Value) -> Option<Ask<Spot>> {
        self.checked(limit, answer, asked)
    }

    fn checked<T>(&self, limit: &Scope, answer: &Value, check: Check<T>) -> Option<T> {
        let given = material(limit, &Numbers::default(), "Pride and Prejudice").unwrap();
        let read: Vec<String> = limit.passages.iter().map(|one| string(&one.text)).collect();
        let read: Vec<&str> = read.iter().map(String::as_str).collect();
        let whole = |section: &&(String, String)| !limit.passages.iter().any(|one| one.href == section.0);
        let later: Vec<&str> = self
            .sections
            .iter()
            .filter(whole)
            .map(|section| section.1.as_str())
            .collect();
        let met = Met::new(&read, &[], limit.up_to);
        check(answer, &given.passages, limit, (&Ahead::new(&read, &later), &met))
    }
}

fn number(limit: &Scope, words: &str) -> i64 {
    let given = material(limit, &Numbers::default(), "Pride and Prejudice").unwrap();
    let at = given.passages.iter().position(|one| string(&one.text).contains(words));
    i64::try_from(at.unwrap_or_else(|| panic!("{words} isn't in\n{}", given.prompt)) + 1).unwrap()
}

fn line(limit: &Scope, text: &str, quote: &str) -> Value {
    json!({"text": text, "passages": [number(limit, quote)], "quote": quote})
}

const ACCEPTED: &str = "she had accepted Mr. Collins";

fn answer(limit: &Scope) -> Value {
    let mut open = line(
        limit,
        "Did Mr. Darcy really wrong Wickham?",
        "Mr. Darcy had wronged him",
    );
    open["passages"]
        .as_array_mut()
        .unwrap()
        .push(json!(number(limit, "would not dance")));
    let mut mother = line(limit, "She doesn’t know yet", "Elizabeth sat with her mother");
    mother["name"] = json!("Mrs. Bennet");
    json!({
        "ideas": false,
        "now": line(limit, "Charlotte is to marry Mr. Collins. Only Elizabeth knows.", ACCEPTED),
        "short": line(limit, "Charlotte is to marry Mr. Collins.", ACCEPTED),
        "open": [open],
        "present": [mother],
        "path": [
            line(limit, "Elizabeth says no to Mr. Collins", "Elizabeth said no, and her mother"),
            line(limit, "Mr. Darcy won't dance with Elizabeth", "Mr. Darcy would not dance"),
        ],
    })
}

fn limit(book: &Book) -> Scope {
    book.scope(3, "said nothing of it.", &[])
}

#[test]
fn a_true_answer_keeps_every_line_with_the_books_own_words() {
    let book = book();
    let limit = limit(&book);
    let told = book
        .judged(&limit, &answer(&limit))
        .unwrap()
        .cited(&book.texts)
        .unwrap();
    assert_eq!(told.now.from[0].quote, ACCEPTED);
    assert_eq!(told.short.unwrap().from[0].spot.chapter, 3);
    let from: Vec<&str> = told.open[0].from.iter().map(|one| one.quote.as_str()).collect();
    assert_eq!(from[0], "Mr. Darcy had wronged him");
    assert!(
        from[1].starts_with("Mr. Darcy would not dance 🦉 with Elizabeth"),
        "{from:?}"
    );
    assert_eq!(told.present[0].name, "Mrs. Bennet");
    let path: Vec<&str> = told.path.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(
        path,
        [
            "Mr. Darcy won't dance with Elizabeth",
            "Elizabeth says no to Mr. Collins"
        ],
        "in the book's order"
    );
}

#[test]
fn a_known_name_in_a_new_form_costs_its_line_and_no_other() {
    let book = book();
    let limit = limit(&book);
    let mut said = answer(&limit);
    said["short"] = line(&limit, "Mrs. Collins has a secret.", ACCEPTED);
    said["open"] = json!([line(&limit, "Will Charlotte Collins be happy?", ACCEPTED)]);
    let mut wife = line(&limit, "Charlotte, soon", ACCEPTED);
    wife["name"] = json!("Mrs. Collins");
    said["present"].as_array_mut().unwrap().push(wife);
    let told = book.judged(&limit, &said).unwrap();
    assert_eq!((told.short, told.open.len(), told.present.len()), (None, 0, 1));
    assert_eq!(told.path.len(), 2);
    said["now"] = line(&limit, "Mrs. Collins is glad.", ACCEPTED);
    assert_eq!(book.judged(&limit, &said), None, "without a headline there is no page");
    said["now"] = line(&limit, "Mr. and Mrs. Bennet don't know it.", ACCEPTED);
    assert!(book.judged(&limit, &said).is_some());
}

#[test]
fn a_line_without_a_real_passage_is_dropped() {
    let book = book();
    let limit = limit(&book);
    let good = answer(&limit);
    let step = |change: &dyn Fn(&mut Value)| {
        let mut said = good.clone();
        change(&mut said["path"][0]);
        book.judged(&limit, &said).unwrap().path.len()
    };
    assert_eq!(step(&|_| {}), 2);
    assert_eq!(step(&|line| line["passages"] = json!([])), 1);
    assert_eq!(step(&|line| line["passages"] = json!([99])), 1);
    assert_eq!(step(&|line| line["passages"] = json!([0])), 1);
    assert_eq!(
        step(&|line| line["passages"] = json!([1])),
        1,
        "the words are elsewhere"
    );
    assert_eq!(
        step(&|line| line["quote"] = json!("Elizabeth said yes, and her mother")),
        1
    );
    assert_eq!(
        step(&|line| line["quote"] = json!("Mrs. Collins welcomed Elizabeth")),
        1
    );
    assert_eq!(
        step(&|line| line["quote"] = json!("said no")),
        1,
        "too short to prove anything"
    );
    assert_eq!(
        step(&|line| line["quote"] = json!("Elizabeth  said no,\nand her mother")),
        2
    );
    let mut said = good.clone();
    said["now"]["quote"] = json!("she had refused Mr. Collins");
    assert_eq!(book.judged(&limit, &said), None);
    assert_eq!(book.judged(&limit, &json!("nonsense")), None);
    assert_eq!(book.judged(&limit, &json!({"now": "x"})), None);
}

#[test]
fn an_invented_number_name_or_quote_and_a_long_line_are_dropped() {
    let book = book();
    let limit = limit(&book);
    let quote = "Elizabeth said no, and her mother";
    for (text, kept) in [
        ("Her mother is angry for 3 days", true),
        ("Her mother is angry for 4 days", false),
        ("Her mother is \"très fâchée\"", true),
        ("Her mother is \"furious\"", false),
        ("Her mother asks Gandalf", false),
        ("Her mother visits Hunsford", false),
        ("What happens in chapter 4", false),
        (
            "Her mother is angry with Elizabeth, and with everyone else in the house",
            false,
        ),
        ("  ", false),
    ] {
        let mut said = answer(&limit);
        said["path"] = json!([line(&limit, text, quote)]);
        assert_eq!(
            book.judged(&limit, &said).unwrap().path.len(),
            usize::from(kept),
            "{text}"
        );
    }
}

#[test]
fn only_so_many_lines_are_kept_and_none_twice() {
    let book = book();
    let limit = limit(&book);
    let mut said = answer(&limit);
    let step = |at: usize| line(&limit, &format!("Step {} of it", "again ".repeat(at)), ACCEPTED);
    said["path"] = Value::Array((0..6).chain(0..6).map(step).chain((6..8).map(step)).collect());
    said["open"] = Value::Array((0..5).map(step).collect());
    let told = book.judged(&limit, &said).unwrap();
    assert_eq!((told.path.len(), told.open.len()), (6, 2));
    let texts: std::collections::HashSet<&str> = told.path.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts.len(), 6);
}

#[test]
fn the_ai_gets_nothing_after_the_place_from_anywhere_in_the_book() {
    let book = book();
    let titles = by_openings(&book.sections);
    let numbers = Numbers::of(Some(&titles));
    let places: Vec<(usize, &str)> = (0..4).flat_map(|at| TOLD[at].map(|line| (at + 1, line))).collect();
    for (read, &(chapter, line)) in places.iter().enumerate() {
        let limit = book.scope(chapter, line, &[]);
        let given = material(&limit, &numbers, "Pride and Prejudice").unwrap();
        for &(_, later) in &places[read + 1..] {
            assert!(
                !given.prompt.contains(later),
                "{later} is still ahead:\n{}",
                given.prompt
            );
        }
        assert!(given.prompt.contains(line));
        assert_eq!(given.prompt.contains("Mrs. Collins"), chapter == 4);
        assert_eq!(given.prompt.contains("The Visit"), chapter == 4);
        let before = plain(&limit, &book.texts, &[]).numbered(&limit, &numbers);
        assert_eq!(before.chapters.len(), chapter);
        assert!(
            before
                .chapters
                .iter()
                .all(|one| usize::try_from(one.number).unwrap() <= chapter)
        );
    }
}

#[test]
fn a_reader_who_went_back_is_held_to_the_earlier_place() {
    let book = book();
    let (early, late) = ((1, "five daughters"), (4, "Colonel Fitzwilliam came to call."));
    let notes = [book.note("a", early, ""), book.note("b", late, "")];
    let whole = book.scope(4, "Lydia ran away with Wickham.", &notes);
    assert_eq!(whole.notes.len(), 2);
    let (href, offset) = book.after(2, "he asked Elizabeth");
    let reached = whole
        .passages
        .iter()
        .rposition(|one| one.href < href || one.href == href && one.start <= offset);
    let limit = until(&whole, reached, (&href, offset));
    assert_eq!((limit.up_to, limit.notes.len()), (Some(2), 1));
    assert_eq!(
        string(&limit.passages.last().unwrap().text),
        "Mr. Collins came to stay, and he asked Elizabeth"
    );
    assert!(
        !material(&limit, &Numbers::default(), "")
            .unwrap()
            .prompt
            .contains("to marry him")
    );
    let kept = Told {
        now: Line {
            text: String::new(),
            from: vec![Spot {
                chapter: 2,
                href,
                start: offset - 5,
                end: offset + 5,
            }],
        },
        short: None,
        open: Vec::new(),
        present: Vec::new(),
        ideas: false,
        path: Vec::new(),
    };
    assert!(kept.within(&whole) && !kept.within(&limit));
    assert_eq!(until(&whole, None, ("c1.xhtml", 0)), Scope::default());
}

#[test]
fn without_ai_there_are_the_last_lines_a_highlight_and_the_newest_note() {
    let book = book();
    let notes = [
        book.note("a", (1, "Jane was the eldest"), ""),
        book.note("b", (1, "would not dance 🦉"), "  "),
        book.note("c", (2, "said no"), ""),
        book.note("d", (1, "wronged him"), "He tells a stranger all this"),
        book.note("e", (2, "every morning"), " Why Charlotte? "),
    ];
    let limit = book.scope(3, "Elizabeth sat with her mother", &notes);
    let newest = ["gone", "a", "d", "e"].map(str::to_owned);
    let titles = by_openings(&book.sections);
    let numbers = Numbers::of(Some(&titles));
    let plain = plain(&limit, &book.texts, &newest).numbered(&limit, &numbers);
    let last = plain.last_lines.unwrap();
    assert!(
        last.quote.ends_with("looked up at the sky."),
        "a half sentence is left out: {last:?}"
    );
    assert!(last.quote.len() <= 250 && last.quote.len() > 100, "{last:?}");
    let marked: Vec<&str> = plain.highlights.iter().map(|one| one.quote.as_str()).collect();
    assert_eq!(marked, ["said no", "would not dance 🦉"], "the nearest first");
    assert_eq!(plain.notes[0].text, "He tells a stranger all this");
    assert_eq!(plain.notes[0].from.quote, "wronged him");
    let chapters: Vec<(i32, &str)> = plain
        .chapters
        .iter()
        .map(|one| (one.number, one.title.as_str()))
        .collect();
    assert_eq!(chapters, [(1, "The Ball"), (2, "The Cousin"), (3, "A Secret")]);
}

#[test]
fn the_last_lines_of_a_very_long_sentence_begin_at_a_word() {
    let text = format!("{} {}.", "word ".repeat(400).trim_end(), "end");
    let end = i32::try_from(text.len()).unwrap();
    let texts: Texts = [("c1".to_owned(), units(&text))].into();
    let last = last_lines(&texts, 1, ("c1", end)).unwrap();
    assert!(
        last.quote.starts_with("word ") && last.quote.ends_with("end."),
        "{last:?}"
    );
    assert!(last.quote.len() <= 250);
    assert_eq!(last_lines(&texts, 1, ("c1", 0)), None);
    assert_eq!(last_lines(&texts, 1, ("elsewhere", 9)), None);
}

fn long_book(chapters: i32, line: &str) -> Material {
    let sections: Vec<(String, String)> = (1..=chapters)
        .map(|chapter| {
            let line = format!("Mara walked to house {chapter}{line}");
            (
                format!("c{chapter}"),
                format!("Chapter {chapter}: Part {chapter}\n{line}\n{line}\n{line}"),
            )
        })
        .collect();
    let end = format!("c{chapters}");
    let whole = ask_scope(&sections, &HashMap::new(), Some((&end, i32::MAX)), &[]).unwrap();
    material(&whole, &Numbers::default(), "Long").unwrap()
}

fn told_of(given: &Material, chapter: i32) -> usize {
    let own = given.passages.iter().filter(|one| one.chapter == chapter);
    own.map(|one| one.text.len()).sum()
}

#[test]
fn a_long_book_shortens_its_chapters_and_leaves_none_out() {
    let short = format!(". {}", FILLER.repeat(12));
    let endless = format!(" {}", "and then went on along the wet grey shore ".repeat(30));
    let dense = "\u{5B57}\u{20000}".repeat(400);
    for (chapters, line) in [
        (150, &short),
        (150, &endless),
        (150, &dense),
        (199, &endless),
        (199, &dense),
    ] {
        let given = long_book(chapters, line);
        let sent: usize = given.passages.iter().map(|one| one.text.len()).sum();
        assert!(sent <= 28_000, "{chapters}: {sent}");
        for chapter in 1..=chapters {
            assert!(told_of(&given, chapter) > 60, "chapter {chapter} of {chapters}");
        }
        assert!(!given.instructions.contains("left out"));
        let texts = given.passages.iter().map(|one| String::from_utf16(&one.text));
        assert!(texts.into_iter().all(|text| text.is_ok()), "no sign is cut in two");
    }
    let given = long_book(150, &endless);
    let far = told_of(&given, 1);
    assert!((60..200).contains(&far), "{far}");
    assert!(
        (2..140).all(|chapter| told_of(&given, chapter).abs_diff(far) < 30),
        "evenly"
    );
    assert!(told_of(&given, 147) > 3 * far, "the nearest are shortened last");
}

#[test]
fn a_chapter_kept_as_one_passage_tells_its_opening_and_its_ending() {
    let chapter = |at: i32| {
        format!(
            "Chapter {at}.\nMara, {}woke in house {at}. {}She slept in barn {at}.",
            "who never slept well in a strange bed, ".repeat(9),
            FILLER.repeat(60)
        )
    };
    let sections: Vec<(String, String)> = (1..=3).map(|at| (format!("c{at}"), chapter(at))).collect();
    let size = int(sections[0].1.len());
    let halves = |(href, _): &(String, String)| (href.clone(), vec![(0, size / 2), (size / 2, size)]);
    let whole = |(href, _): &(String, String)| (href.clone(), vec![(0, size)]);
    let told = |spans: &HashMap<String, Vec<(i32, i32)>>, end: i32| {
        let limit = ask_scope(&sections, spans, Some(("c3", end)), &[]).unwrap();
        let given = material(&limit, &Numbers::default(), "Barns").unwrap();
        for at in [1, 2] {
            assert!(given.prompt.contains(&format!("woke in house {at}.")), "{at}");
            assert!(given.prompt.contains(&format!("She slept in barn {at}.")), "{at}");
        }
        assert!(!given.prompt.contains("barn 3"), "it is still ahead");
        given
    };
    told(&sections.iter().map(whole).collect(), size - 30);
    let given = told(&sections.iter().map(halves).collect(), size / 2 + 90);
    let last = given.prompt.split("# The last pages").nth(1).unwrap();
    assert!((3_000..4_200).contains(&last.len()), "{}", last.len());
    assert!(given.prompt.contains("woke in house 3."));
}

#[test]
fn a_book_too_long_for_that_says_what_is_left_out() {
    let given = long_book(300, &format!(". {}", FILLER.repeat(12)));
    let sent: usize = given.passages.iter().map(|one| one.text.len()).sum();
    assert!((20_000..=28_000).contains(&sent), "{sent}");
    let first = given.passages[0].chapter;
    assert!((95..=105).contains(&first), "{first}");
    assert!((first..=300).all(|chapter| told_of(&given, chapter) > 0));
    let rules = given.instructions.split("The fields").next().unwrap();
    assert!(rules.contains("everything before passage 1 is left out. You don't know what happens there."));
}

#[test]
fn a_chapters_people_are_told_apart_by_the_name_the_book_gives_them() {
    let text = "Mr. Darcy bowed. Mr. Darcy\u{2019}s friend smiled. Darcy left. Mr. Darcy slept. Miss Darcy sat by Elizabeth. \
        Then Miss Darcy sang. Miss Darcy smiled. Natural Selection acts. Natural Selection waits.";
    let sections = [("c1".to_owned(), format!("{text} {FILLER}"))];
    let limit = ask_scope(&sections, &HashMap::new(), Some(("c1", i32::MAX)), &[]).unwrap();
    let prompt = material(&limit, &Numbers::default(), "Long").unwrap().prompt;
    let people = prompt.lines().find(|line| line.starts_with("- ")).unwrap();
    assert_eq!(people, "- In it: Mr. Darcy, Miss Darcy.");
}

fn asking(limit: &Scope) -> Value {
    json!({"ask": {
        "text": "Why does Charlotte’s news stay a secret?",
        "points": [
            line(limit, "Charlotte has said yes to Mr. Collins", ACCEPTED),
            line(limit, "Elizabeth knows and says nothing", "said nothing of it"),
            line(limit, "He had asked Elizabeth first", "he asked Elizabeth to marry him"),
        ],
    }})
}

#[test]
fn a_question_needs_two_points_the_book_holds() {
    let book = book();
    let limit = limit(&book);
    let good = asking(&limit);
    let ask = book.asked(&limit, &good).unwrap();
    assert_eq!(ask.points.len(), 3);
    assert_eq!(ask.cited(&book.texts).unwrap().points[0].from[0].quote, ACCEPTED);
    let points = |changed: &[usize]| {
        let mut said = good.clone();
        for &at in changed {
            said["ask"]["points"][at]["quote"] = json!("Mrs. Collins welcomed Elizabeth");
        }
        book.asked(&limit, &said).map(|ask| ask.points.len())
    };
    assert_eq!((points(&[0]), points(&[0, 1])), (Some(2), None));
    for (text, kept) in [
        ("Why did Elizabeth say no?", true),
        ("Tell me about Charlotte.", false),
        ("", false),
        ("Why will Mrs. Collins be sorry?", false),
        ("What happens at Hunsford?", false),
        ("Why were there 7 of them?", false),
    ] {
        let mut said = good.clone();
        said["ask"]["text"] = json!(text);
        assert_eq!(book.asked(&limit, &said).is_some(), kept, "{text}");
    }
    let mut long = good;
    long["ask"]["text"] = json!(format!("Why {}?", "so ".repeat(40)));
    assert_eq!(book.asked(&limit, &long), None);
}

#[test]
fn a_catch_up_stands_without_a_question_and_never_says_it_aloud() {
    let book = book();
    let limit = limit(&book);
    let mut said = answer(&limit);
    assert_eq!(book.asked(&limit, &said), None);
    said["ask"] = asking(&limit)["ask"].clone();
    let page = Page {
        told: book.judged(&limit, &said).unwrap(),
        ask: book.asked(&limit, &said),
    };
    assert!(page.ask.is_some() && !page.told.aloud().contains("secret"));
    let kept = serde_json::to_string(&page).unwrap();
    assert_eq!(serde_json::from_str::<Page<Spot>>(&kept).unwrap(), page);
    let old = serde_json::to_string(&page.told).unwrap();
    let old: Page<Spot> = serde_json::from_str(&old).unwrap();
    assert_eq!(
        (&old.told, &old.ask),
        (&page.told, &None),
        "one kept before still counts"
    );
    said["ask"] = json!("nonsense");
    assert_eq!(book.asked(&limit, &said), None);
    assert!(book.judged(&limit, &said).is_some());
}

#[test]
fn the_ai_is_told_the_printed_chapter_or_none() {
    let book = book();
    let limit = book.scope(3, "Elizabeth sat with her mother", &[]);
    let titles: Vec<(String, String)> = book
        .sections
        .iter()
        .zip(["Chapter XX", "Chapter XXI", "Chapter XXII", "Chapter XXIII"])
        .map(|((href, _), title)| (href.clone(), title.to_owned()))
        .collect();
    let contents = by_openings(&titles);
    let printed = material(&limit, &Numbers::of(Some(&contents)), "").unwrap().prompt;
    assert!(
        printed.contains("(chapter 22)") && printed.contains("\n21. "),
        "{printed}"
    );
    assert!(!printed.contains("(chapter 3)") && !printed.contains("chapter 23"));
    let unknown = material(&limit, &Numbers::default(), "").unwrap().prompt;
    assert!(!unknown.contains("(chapter"), "{unknown}");
}
