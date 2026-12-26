use super::super::scope::ask_scope;
use super::*;
use std::collections::HashMap;

const PLENTY: i32 = 200_000;
const WHOLE: Page = Page {
    chars: 12_000,
    bytes: None,
};

fn section(title: &str, line: &str, times: usize) -> String {
    let lines: Vec<String> = (1..=times).map(|n| line.replace('#', &n.to_string())).collect();
    format!("{title}\n\n{}", lines.join("\n\n"))
}

fn sections() -> Vec<(String, String)> {
    vec![
        (
            "one".into(),
            section(
                "1. The Road",
                "Line #: Mara walked past the stones while the lantern swung.",
                300,
            ),
        ),
        (
            "two".into(),
            section(
                "2. The Ferry",
                "Gate # was shut to Jory Vale. Jory Vale opened the gate and the ferry bell rang # times.",
                40,
            ),
        ),
        (
            "three".into(),
            section("3. The Fire", "Secret #: Mara lost the lantern to Corvane.", 40),
        ),
    ]
}

fn read_to(href: &str, offset: i32) -> Scope {
    ask_scope(&sections(), &HashMap::new(), Some((href, offset)), &[]).unwrap()
}

fn text_of(told: &Told) -> &str {
    told.json["text"].as_str().unwrap()
}

#[test]
fn chapters_and_their_text_stop_at_the_readers_place() {
    let scope = read_to("two", 500);
    let told = chapters(&scope, 3).unwrap();
    assert_eq!((told.count, told.summary.as_str()), (2, "Chapter 2 of 3"));
    assert_eq!(told.json["read"][0]["title"], "The Road");
    assert_eq!(told.json["read"][1]["current"], true);
    assert!(!told.json.to_string().contains("Fire"));

    let whole = sections();
    let first = chapter(&scope, 1, 0, WHOLE, PLENTY).unwrap();
    assert_eq!(
        (&first.json["end"], &first.json["more"]),
        (&json!(12_000), &json!(true))
    );
    let rest = chapter(&scope, 1, 12_000, WHOLE, PLENTY).unwrap();
    assert_eq!(rest.json["more"], false);
    assert_eq!(format!("{}{}", text_of(&first), text_of(&rest)), whole[0].1);
    let second = chapter(&scope, 2, 0, WHOLE, PLENTY).unwrap();
    assert!(whole[1].1.starts_with(text_of(&second)) && text_of(&second).len() <= 500);
    assert_eq!(chapter(&scope, 3, 0, WHOLE, PLENTY), Err(Failure("passage_not_read")));
    assert_eq!(chapter(&scope, 2, 500, WHOLE, PLENTY), Err(Failure("invalid_chapter")));
    assert_eq!(chapters(&Scope::default(), 3), Err(Failure("passage_not_read")));

    let outline = chapter(&scope, 1, 0, WHOLE, 3_000).unwrap();
    assert_eq!(outline.json["outline"], true);
    assert!(size(&outline.json) < 3_000);
}

#[test]
fn a_chapter_in_pieces_fits_a_programs_limit_and_says_where_the_others_start() {
    for line in [
        "Line #: “Mara walked past the stones,” he said.",
        "#: \"\\\t\u{1}é🚲\"",
        "#",
    ] {
        let sections = [("one".to_owned(), section("1. The \"Road\"", line, 2_000))];
        let scope = ask_scope(&sections, &HashMap::new(), Some(("one", 1_000_000)), &[]).unwrap();
        let page = Page {
            chars: 12_000,
            bytes: Some(4_100),
        };
        let piece = |offset| chapter(&scope, 1, offset, page, PLENTY).unwrap();
        let first = piece(0);
        let mut starts = vec![0];
        while piece(*starts.last().unwrap()).json["more"] == true {
            starts.push(int(at(i32::try_from(
                piece(*starts.last().unwrap()).json["end"].as_i64().unwrap(),
            )
            .unwrap())));
        }
        let listed = first.json["rest"].as_array().unwrap();
        assert_eq!(
            *listed,
            starts[1..]
                .iter()
                .take(12)
                .map(|&start| json!(start))
                .collect::<Vec<_>>()
        );
        let told: Vec<Told> = starts.iter().map(|&start| piece(start)).collect();
        assert_eq!(told.iter().map(text_of).collect::<String>(), chapter_words(&scope));
        let sizes: Vec<usize> = told.iter().map(|one| one.json.to_string().len()).collect();
        assert!(sizes.iter().all(|&size| size <= 4_100), "{line}: {sizes:?}");
        assert!(sizes[0] > 3_850, "{line}: {sizes:?}");
        assert!(told.last().unwrap().json["rest"].is_null());
    }
}

fn chapter_words(scope: &Scope) -> String {
    string(&chapter_text(scope, 1))
}

#[test]
fn a_recap_is_shorter_for_a_program_that_cuts_long_results() {
    let sections: Vec<(String, String)> = (1..=30)
        .map(|n| {
            (
                format!("c{n}"),
                section(&format!("{n}. The Road"), "Line #: Mara walked past the stones.", 40),
            )
        })
        .collect();
    let scope = ask_scope(&sections, &HashMap::new(), Some(("c30", 1_000)), &[]).unwrap();
    let size = |bytes| recap(&scope, None, None, PLENTY, bytes).unwrap().json.to_string().len();
    assert!(size(None) > 12_000 && size(Some(10_100)) < 10_100);
}

#[test]
fn search_finds_whole_words_only_in_what_was_read() {
    let scope = read_to("two", 500);
    let found = search(&scope, "Line 2", PLENTY).unwrap();
    assert_eq!((&found.json["total"], found.summary.as_str()), (&json!(1), "1 match"));
    let at = found.json["matches"][0]["offset"].as_i64().unwrap();
    let there = chapter(
        &scope,
        1,
        i32::try_from(at).unwrap(),
        Page { chars: 7, bytes: None },
        PLENTY,
    )
    .unwrap();
    assert_eq!(text_of(&there), "Line 2:");
    assert_eq!(search(&scope, "the ferry bell rang 3 times", PLENTY).unwrap().count, 1);
    for unread in ["the ferry bell rang 40 times", "Corvane", "secret lantern"] {
        let none = search(&scope, unread, PLENTY).unwrap();
        assert_eq!((none.count, none.summary.as_str()), (0, "No matches"), "{unread}");
    }
    let apart = search(&scope, "stones Mara", PLENTY).unwrap();
    assert_eq!(
        (&apart.json["mode"], &apart.json["more"]),
        (&json!("all words"), &json!(true))
    );
    assert_eq!(apart.count, 20);
    let tight = search(&scope, "lantern", 1_000).unwrap();
    assert!((1..10).contains(&tight.count) && size(&tight.json) <= 1_000);
    assert_eq!(search(&scope, "lantern", 100), Err(Failure("turn_budget_used")));
    assert_eq!(search(&scope, " ’ ", PLENTY), Err(Failure("invalid_query")));
}

#[test]
fn names_and_recaps_know_only_what_was_read() {
    let scope = read_to("two", 500);
    let jory = xray(&scope, "jory").unwrap();
    assert_eq!(
        (&jory.json["name"], &jory.json["firstChapter"]),
        (&json!("Jory Vale"), &json!(2))
    );
    assert!((1..=12).contains(&jory.json["total"].as_i64().unwrap()));
    assert_eq!(xray(&scope, "Corvane").unwrap().summary, "Not met yet");

    let told = recap(&scope, None, Some(9), PLENTY, None).unwrap();
    assert_eq!((&told.json["to"], told.summary.as_str()), (&json!(2), "Chapters 1–2"));
    assert_eq!(told.json["chapters"][1]["people"], json!(["Jory Vale"]));
    let text = told.json.to_string();
    assert!(!text.contains("Gate 30") && !text.contains("Secret"));
    assert_eq!(
        recap(&scope, Some(3), None, PLENTY, None),
        Err(Failure("passage_not_read"))
    );
    assert_eq!(
        recap(&scope, Some(2), Some(1), PLENTY, None),
        Err(Failure("invalid_chapter"))
    );
    assert_eq!(recap(&scope, None, None, 500, None), Err(Failure("turn_budget_used")));
}

#[test]
fn text_is_never_cut_inside_a_character() {
    let text: Vec<u16> = "ab🚲cd".encode_utf16().collect();
    assert_eq!((cut(&text, 0, 3), cut(&text, 0, 4), cut(&text, 2, 99)), (2, 4, 6));
    assert_eq!((start_near(&text, 3), start_near(&text, 2)), (4, 2));
    assert_eq!(many(1_234_567, "word", "words"), "1,234,567 words");
}
