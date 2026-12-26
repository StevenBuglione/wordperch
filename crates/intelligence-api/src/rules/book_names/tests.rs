use super::*;

const PARTY: [&str; 4] = [
    "Mr. Darcy bowed to Miss Bingley. Darcy went to the window.",
    "“It is warm,” said Miss Bingley. Miss Bingley went to Pemberley with Mr. Bingley.",
    "Mr. Bingley laughed. “It is late,” said Mr. Bingley. He had walked to Pemberley.",
    "Natural Selection is slow. Mr. Darcy left. Natural Selection is sure. They came from Pemberley. Natural Selection!",
];

fn scope(texts: &[&str]) -> Scope {
    let mut start = 40;
    let mut passages = Vec::new();
    for (chapter, text) in (1..).zip(texts) {
        let text: Vec<u16> = text.encode_utf16().collect();
        let end = start + int(text.len());
        passages.push(Passage {
            chapter,
            href: "whole.xhtml".to_owned(),
            start,
            end,
            text,
        });
        start = end + 1;
    }
    Scope {
        up_to: Some(int(texts.len())),
        numbered: true,
        passages,
        notes: Vec::new(),
    }
}

#[test]
fn every_place_is_where_the_name_stands_in_the_readers_own_passages() {
    let scope = scope(&PARTY);
    let names = BookNames::new(&scope);
    let mut met: Vec<(String, usize, String)> = Vec::new();
    for hit in &names.hits {
        let text = &scope.passages.get(hit.passage).unwrap().text;
        let there = String::from_utf16_lossy(text.get(hit.at..).unwrap());
        met.push((hit.name.clone(), hit.passage, there.chars().take(5).collect()));
    }
    let seen: Vec<(&str, usize, &str)> = met
        .iter()
        .map(|(name, at, text)| (name.as_str(), *at, text.as_str()))
        .collect();
    let expected = [
        ("Mr. Darcy", 0, "Mr. D"),
        ("Miss Bingley", 0, "Miss "),
        ("Mr. Darcy", 0, "Darcy"),
        ("Miss Bingley", 1, "Miss "),
        ("Miss Bingley", 1, "Miss "),
        ("Pemberley", 1, "Pembe"),
        ("Mr. Bingley", 1, "Mr. B"),
        ("Mr. Bingley", 2, "Mr. B"),
        ("Mr. Bingley", 2, "Mr. B"),
        ("Pemberley", 2, "Pembe"),
        ("Mr. Darcy", 3, "Mr. D"),
        ("Pemberley", 3, "Pembe"),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn a_name_is_known_the_way_the_book_writes_it_and_no_other_way() {
    let names = BookNames::new(&scope(&PARTY));
    assert_eq!(names.called("Darcy"), Some("Mr. Darcy"));
    assert_eq!(names.called("Miss Bingley"), Some("Miss Bingley"));
    assert_eq!(names.called("Pemberley"), Some("Pemberley"));
    for unknown in ["Bingley", "Natural Selection", "Mr. Wickham"] {
        assert_eq!(names.called(unknown), None, "{unknown}");
    }
    assert_eq!((names.kind("Mr. Darcy"), names.kind("Pemberley")), ("person", "place"));
    assert!(names.people().all(|hit| hit.name != "Pemberley"));
}

#[test]
fn a_list_of_names_ends_before_it_gets_long() {
    let names = ["Mr. Darcy", "Miss Bingley", "Jane"];
    let told = |letters| fitting(names.into_iter(), letters).collect::<Vec<_>>();
    assert_eq!(told(31), names);
    assert_eq!(told(30), ["Mr. Darcy", "Miss Bingley"]);
    assert_eq!(told(3), ["Mr. Darcy"]);
}
