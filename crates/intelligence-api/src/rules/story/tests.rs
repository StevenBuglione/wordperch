use super::super::scope::Scope;
use super::super::xray::{xray_index, xray_person};
use super::*;

const LETTERS: &str = "Letters\nA novel\nby Clara Voss";

const PREFACE: &str = "PREFACE\nBY HUGO LENZ\n\
Clara Voss wrote this book in a rented room above a bakery, and Clara Voss never called it finished in her life.\n\
“I burned the first ending,” said Clara Voss. Hugo Lenz printed it. Hugo Lenz lost money. Hugo Lenz smiled.\n\
Clara Voss died in the spring, and Clara Voss left no other book behind her, only a drawer full of letters.";

const FERRY: &str = "Chapter 1\n\
Nora laughed at the river, and pulled off her boots before anybody on the quay could think of stopping her.\n\
“Nobody crosses tonight,” said Tomas.\n“Then I shall swim,” said Nora.\nTomas sighed. Nora smiled.\n\
“You will drown,” said Tomas.\nNora went home.";

const LICENSE: &str = "THE FULL PROJECT GUTENBERG LICENSE\n\
Abel Hart began the collection. Abel Hart typed the first text, and Abel Hart gave it to everyone who wanted it.\n\
Section 1. General terms\nAbel Hart asked for nothing in return.";

fn part(href: &str, text: &str) -> Passage {
    let text: Vec<u16> = text.encode_utf16().collect();
    Passage {
        chapter: 1,
        href: href.to_owned(),
        start: 0,
        end: i32::try_from(text.len()).unwrap(),
        text,
    }
}

fn read(parts: &[(&str, &str)]) -> Scope {
    Scope {
        up_to: Some(1),
        numbered: true,
        passages: parts.iter().map(|(href, text)| part(href, text)).collect(),
        notes: Vec::new(),
    }
}

fn names(scope: &Scope) -> Vec<String> {
    let index = xray_index(scope, "book", None, None, None).unwrap();
    let mut names: Vec<String> = index.entries.into_iter().map(|entry| entry.name).collect();
    names.sort();
    names
}

#[test]
fn the_author_a_preface_and_the_license_are_not_people_in_the_story() {
    let apart = [
        ("title", LETTERS),
        ("preface", PREFACE),
        ("one", FERRY),
        ("license", LICENSE),
    ];
    assert_eq!(names(&read(&apart)), ["Nora", "Tomas"]);
    let whole = [LETTERS, PREFACE, FERRY, LICENSE].join("\n");
    assert_eq!(names(&read(&[("book", &whole)])), ["Nora", "Tomas"]);
    assert_eq!(xray_person(&read(&apart), "Clara Voss").total, 0);
}

#[test]
fn a_preface_in_spanish_is_left_out_too() {
    let preface = PREFACE.replace("PREFACE\nBY", "PREFACIO\nPOR");
    assert_eq!(
        names(&read(&[("preface", &preface), ("one", FERRY)])),
        ["Nora", "Tomas"]
    );
}

#[test]
fn the_word_preface_in_a_list_of_contents_hides_nothing() {
    let book = format!("Contents\nPreface\nThe Ferry\n{}", FERRY.replace("Chapter 1\n", ""));
    assert_eq!(names(&read(&[("book", &book)])), ["Nora", "Tomas"]);
}

#[test]
fn a_spanish_moment_is_a_whole_sentence() {
    let text = "La Sra. Orme abrió la puerta.\nEl Sr. Vega saludó a la Sra. Orme y al Dr. Ruiz con prisa.\n\
La Sra. Orme sonrió.\nLa Srta. Orme cantó.\nEl Dr. Ruiz bebió un café con el Sr. Vega.";
    let scope = read(&[("uno", text)]);
    let found = super::super::ask::sentences(&scope.passages[0].text);
    let found: Vec<String> = found
        .into_iter()
        .map(|(from, to)| string(&scope.passages[0].text[from..to]))
        .collect();
    assert_eq!(found, text.split('\n').collect::<Vec<_>>());
}

#[test]
fn an_author_who_walks_into_the_story_is_a_person_from_there_on() {
    let own = "Chapter 1\n\
Clara Voss laughed at the river, and Clara Voss pulled off her boots before anybody could think of stopping her.\n\
“Nobody crosses tonight,” said Tomas.\n“Then I shall swim,” said Clara Voss.\nTomas sighed. Tomas slept.";
    let before = read(&[("title", LETTERS), ("preface", PREFACE)]);
    assert_eq!(names(&before), Vec::<String>::new());
    for parts in [
        vec![("title", LETTERS), ("preface", PREFACE), ("one", own)],
        vec![("title", LETTERS), ("one", own)],
    ] {
        let scope = read(&parts);
        assert_eq!(names(&scope), ["Clara Voss", "Tomas"]);
        let person = xray_person(&scope, "Clara Voss");
        assert!(!person.moments.is_empty(), "{person:?}");
        assert!(person.moments.iter().all(|moment| moment.href == "one"), "{person:?}");
    }
}
