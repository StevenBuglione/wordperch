use std::collections::HashMap;

use wordperch_content::blocks::reading_blocks;
use wordperch_content::contents::PageMark;
use wordperch_core::reading::units;

use super::*;
use crate::rules::returning::{Plain, material};
use crate::rules::scope::ask_scope;
use crate::rules::text::{contains, string};

const PART: &str = "The valley kept its own hours, and the ferry kept none at all that winter. ";

type Row<'a> = (&'a str, Option<usize>, &'a str, usize);

pub(in crate::rules) fn contents(rows: &[Row<'_>], sections: &[(String, String)]) -> Contents {
    let mut places: Vec<(String, usize)> = sections.iter().map(|(href, _)| (href.clone(), 0)).collect();
    places.extend(rows.iter().map(|(_, _, href, offset)| ((*href).to_owned(), *offset)));
    let order = |href: &str| sections.iter().position(|(own, _)| own == href);
    places.sort_by_key(|(href, offset)| (order(href), *offset));
    let page = |href: &str, offset| places.iter().position(|(own, at)| own == href && *at == offset);
    let marks = rows.iter().map(|(title, parent, href, offset)| PageMark {
        title: (*title).to_owned(),
        parent: *parent,
        page: page(href, *offset),
    });
    Contents::paged(&places, marks.collect())
}

pub(in crate::rules) fn by_openings(sections: &[(String, String)]) -> Contents {
    let opening = |text: &'_ str| text.lines().next().unwrap_or_default().to_owned();
    let titles: Vec<String> = sections.iter().map(|(_, text)| opening(text)).collect();
    let rows = sections.iter().zip(&titles);
    let rows: Vec<Row<'_>> = rows
        .map(|((href, _), title)| (title.as_str(), None, href.as_str(), 0))
        .collect();
    contents(&rows, sections)
}

pub(in crate::rules) fn files(files: &[(&str, &[&str])]) -> Vec<(String, String)> {
    let filler = PART.repeat(9);
    let filler = filler.trim();
    let one = |name: &&str| {
        let scene = format!("The keeper of {name} counted every lantern twice before the bell.");
        format!("{name}\n\n{filler}\n\n{filler}\n\n{scene}\n\n")
    };
    files
        .iter()
        .map(|(href, names)| ((*href).to_owned(), names.iter().map(one).collect()))
        .collect()
}

pub(in crate::rules) fn begins(sections: &[(String, String)], href: &str, name: &str) -> usize {
    let text = &sections.iter().find(|(own, _)| own == href).unwrap().1;
    text.find(name).unwrap()
}

pub(in crate::rules) fn blocks(sections: &[(String, String)]) -> HashMap<String, Vec<(i32, i32)>> {
    let mut spans: HashMap<String, Vec<(i32, i32)>> = HashMap::new();
    for block in reading_blocks(sections.iter().map(|(href, text)| (href.as_str(), text.as_str()))) {
        let span = (int(block.start), int(block.end));
        spans.entry(block.href).or_default().push(span);
    }
    spans
}

pub(in crate::rules) fn read(sections: &[(String, String)], (href, end): (&str, usize)) -> Scope {
    let end = i32::try_from(end).unwrap();
    ask_scope(sections, &blocks(sections), Some((href, end)), &[]).unwrap()
}

fn chapters(numbers: &Numbers<'_>, sections: &[(String, String)], place: (&str, usize)) -> Vec<(i32, Option<String>)> {
    let here = (place.0, i32::try_from(place.1).unwrap());
    let read = numbers.read(&numbers.scope(&read(sections, place), Some(here)), Some(here));
    read.into_iter().map(|one| (one.number, one.title)).collect()
}

fn told(numbers: &Numbers<'_>, sections: &[(String, String)], name: &str) -> i32 {
    let scene = units(&format!("The keeper of {name} counted"));
    let last = sections.last().unwrap();
    let whole = numbers.scope(&read(sections, (&last.0, last.1.len())), None);
    let mut passages = whole.passages.iter();
    let holds = |passage: &&Passage| contains(&passage.text, &scene);
    passages.find(holds).unwrap().chapter
}

#[test]
fn several_chapters_in_a_file_keep_their_printed_numbers() {
    let sections = files(&[
        ("one", &["Preface", "Alder", "Birch"]),
        ("two", &["Cedar", "Damson", "Elder"]),
    ]);
    let at = |href, name| begins(&sections, href, name);
    let contents = contents(
        &[
            ("Preface", None, "one", 0),
            ("Chapter I.", None, "one", at("one", "Alder")),
            ("“The Ferry.” CHAPTERII.", None, "one", at("one", "Birch")),
            ("CHAPTER III", None, "two", 0),
            ("Chapter 4: Damson", None, "two", at("two", "Damson")),
            ("CHAPTER V", None, "two", at("two", "Elder")),
        ],
        &sections,
    );
    let numbers = Numbers::of(Some(&contents));
    let damson = Some("Damson".to_owned());
    let all = [(1, None), (2, None), (3, None), (4, damson), (5, None)];
    assert_eq!(chapters(&numbers, &sections, ("two", at("two", "Elder") + 1)), all);
    assert_eq!(chapters(&numbers, &sections, ("two", 1)), all[..3]);
    for (name, number) in [("Alder", 1), ("Birch", 2), ("Cedar", 3), ("Damson", 4), ("Elder", 5)] {
        assert_eq!(told(&numbers, &sections, name), number, "{name}");
    }
}

#[test]
fn a_prologue_and_an_epilogue_have_no_number() {
    let sections = files(&[
        ("before", &["Prologue"]),
        ("first", &["Alder"]),
        ("second", &["Birch"]),
        ("after", &["Epilogue"]),
    ]);
    let rows = [
        ("Prologue", None, "before", 0),
        ("One", None, "first", 0),
        ("Two", None, "second", 0),
        ("Epilogue", None, "after", 0),
    ];
    let contents = contents(&rows, &sections);
    let numbers = Numbers::of(Some(&contents));
    assert_eq!(chapters(&numbers, &sections, ("before", 900)), []);
    assert_eq!(told(&numbers, &sections, "Prologue"), 0);
    assert_eq!(told(&numbers, &sections, "Birch"), 2);
    assert_eq!(told(&numbers, &sections, "Epilogue"), 0);
    let ended = numbers.scope(&read(&sections, ("after", 900)), Some(("after", 900)));
    assert_eq!(ended.up_to, Some(3), "both chapters are behind the reader");
}

#[test]
fn a_part_between_two_chapters_never_names_the_next_one() {
    let sections = files(&[
        ("first", &["Alder"]),
        ("second", &["Birch"]),
        ("between", &["Interlude"]),
        ("third", &["Cedar"]),
    ]);
    let rows = [
        ("Chapter 1", None, "first", 0),
        ("Chapter 2", None, "second", 0),
        ("Interlude", None, "between", 0),
        ("Chapter 3: The Wedding", None, "third", 0),
    ];
    let contents = contents(&rows, &sections);
    let numbers = Numbers::of(Some(&contents));
    let read = [(1, None), (2, None)];
    for offset in [0, 900] {
        assert_eq!(chapters(&numbers, &sections, ("between", offset)), read);
    }
    let begun = chapters(&numbers, &sections, ("third", 0));
    assert_eq!(begun.last(), Some(&(3, Some("The Wedding".to_owned()))));
}

#[test]
fn named_chapters_and_numbers_that_start_again_are_never_counted() {
    let sections = files(&[("one", &["Alder", "Birch"]), ("two", &["Cedar", "Damson"])]);
    let (second, fourth) = (begins(&sections, "one", "Birch"), begins(&sections, "two", "Damson"));
    let named = [
        ("The Alder", None, "one", 0),
        ("The Birch", None, "one", second),
        ("The Cedar", None, "two", 0),
        ("The Damson", None, "two", fourth),
    ];
    let again = [
        ("Volume I", None, "one", 0),
        ("Chapter 1", Some(0), "one", 0),
        ("Chapter 2", Some(0), "one", second),
        ("Volume II", None, "two", 0),
        ("Chapter 1", Some(3), "two", 0),
        ("Chapter 2", Some(3), "two", fourth),
    ];
    let parts = [
        ("I. The Valley", None, "one", 0),
        ("1", Some(0), "one", 0),
        ("2", Some(0), "one", second),
        ("II. The River", None, "two", 0),
        ("1", Some(3), "two", 0),
        ("2", Some(3), "two", fourth),
    ];
    for rows in [&named[..], &again, &parts, &[]] {
        let contents = contents(rows, &sections);
        let numbers = Numbers::of(Some(&contents));
        assert!(numbers.is_empty(), "{rows:?}");
        assert_eq!(chapters(&numbers, &sections, ("two", fourth + 900)), []);
        assert_eq!(told(&numbers, &sections, "Cedar"), 0);
    }
    assert!(Numbers::of(None).is_empty());
}

#[test]
fn chapters_counted_on_through_the_parts_keep_their_numbers() {
    let sections = files(&[("one", &["Alder", "Birch"]), ("two", &["Cedar", "Damson"])]);
    let at = |href, name| begins(&sections, href, name);
    let rows = [
        ("Part One", None, "one", 0),
        ("Chapter 1", Some(0), "one", 0),
        ("Chapter 2", Some(0), "one", at("one", "Birch")),
        ("Part Two", None, "two", 0),
        ("Chapter 3", Some(3), "two", 0),
        ("1. By the river", Some(4), "two", 300),
        ("Chapter 4", Some(3), "two", at("two", "Damson")),
    ];
    let contents = contents(&rows, &sections);
    let numbers = Numbers::of(Some(&contents));
    for (name, number) in [("Alder", 1), ("Birch", 2), ("Cedar", 3), ("Damson", 4)] {
        assert_eq!(told(&numbers, &sections, name), number, "{name}");
    }
}

#[test]
fn chapters_that_lead_to_the_same_place_are_not_guessed() {
    let sections = files(&[("one", &["Alder", "Birch", "Cedar"]), ("two", &["Damson"])]);
    let rows = [
        ("Chapter 1", None, "one", 0),
        ("Chapter 2", None, "one", 0),
        ("Chapter 3", None, "one", 0),
        ("Chapter 4", None, "two", 0),
    ];
    let contents = contents(&rows, &sections);
    let numbers = Numbers::of(Some(&contents));
    for (name, number) in [("Alder", 0), ("Birch", 0), ("Cedar", 0), ("Damson", 4)] {
        assert_eq!(told(&numbers, &sections, name), number, "{name}");
    }
}

fn novel() -> (Vec<(String, String)>, Contents) {
    let names = ["Alder", "Birch", "Cedar", "Damson", "Elder", "Fir", "Gorse", "Hazel"];
    let sections = files(&[("one", &names[..5]), ("two", &names[5..])]);
    let titles: Vec<String> = (1..)
        .zip(names)
        .map(|(at, name)| format!("Chapter {at}: {name}"))
        .collect();
    let href = |at: usize| if at < 5 { "one" } else { "two" };
    let rows: Vec<Row<'_>> = (titles.iter().zip(names).enumerate())
        .map(|(at, (title, name))| (title.as_str(), None, href(at), begins(&sections, href(at), name)))
        .collect();
    let contents = contents(&rows, &sections);
    (sections, contents)
}

#[test]
fn a_block_that_runs_across_chapters_is_cut_where_they_begin() {
    let (sections, contents) = novel();
    let numbers = Numbers::of(Some(&contents));
    let blocks = blocks(&sections);
    assert_eq!(
        (blocks["one"].len(), blocks["two"].len()),
        (1, 1),
        "one block holds several chapters"
    );
    let place = ("two", begins(&sections, "two", "Hazel"));
    let every: Vec<i32> = chapters(&numbers, &sections, place).iter().map(|one| one.0).collect();
    assert_eq!(every, [1, 2, 3, 4, 5, 6, 7, 8]);
    let limit = numbers.scope(&read(&sections, place), None);
    assert!(limit.passages.iter().all(|passage| passage.chapter > 0));
    assert_eq!(
        numbers.newest(&read(&sections, place)),
        Some(7),
        "the last one hasn't been read yet"
    );
    for passage in &limit.passages {
        let text = &sections.iter().find(|(href, _)| *href == passage.href).unwrap().1;
        let (from, to) = (
            usize::try_from(passage.start).unwrap(),
            usize::try_from(passage.end).unwrap(),
        );
        assert_eq!(text[from..to], string(&passage.text), "a piece keeps its place");
    }
}

#[test]
fn the_catch_up_lists_every_chapter_of_a_long_block() {
    let (sections, contents) = novel();
    let numbers = Numbers::of(Some(&contents));
    let limit = read(&sections, ("two", begins(&sections, "two", "Hazel")));
    let listed = Plain::default().numbered(&limit, &numbers).chapters;
    let listed: Vec<i32> = listed.iter().map(|chapter| chapter.number).collect();
    assert_eq!(listed, [3, 4, 5, 6, 7], "the last five read");
    let prompt = material(&limit, &numbers, "").unwrap().prompt;
    for name in ["1. Alder.", "4. Damson.", "7. Gorse."] {
        assert!(prompt.contains(name), "{name}: {prompt}");
    }
    assert!(!prompt.contains("8. Hazel"));
}

#[test]
fn a_paragraph_cut_in_two_by_a_block_is_one_again() {
    let (sections, _) = novel();
    let sections = [("one".to_owned(), sections[0].1.repeat(3))];
    let blocks = blocks(&sections);
    assert!(blocks["one"].len() > 1);
    let end = Some(("one", int(sections[0].1.len())));
    let cut = ask_scope(&sections, &blocks, end, &[]).unwrap();
    let whole = ask_scope(&sections, &HashMap::new(), end, &[]).unwrap();
    let joined = in_paragraphs(&cut).passages;
    let split = whole
        .passages
        .iter()
        .filter(|passage| !joined.contains(passage))
        .count();
    assert!(split < blocks["one"].len(), "only a space at a cut is lost: {split}");
    assert_eq!(in_paragraphs(&whole).passages, whole.passages);
}

fn names(rows: &[Row<'_>], sections: &[(String, String)]) -> Vec<(String, Option<String>)> {
    let contents = contents(rows, sections);
    let every = Names::of(Some(&contents), "The Ferry: A Tale").every;
    every.into_iter().map(|name| (name.title, name.part)).collect()
}

fn named(names: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
    let own = |(title, part): &(&str, Option<&str>)| ((*title).to_owned(), part.map(str::to_owned));
    names.iter().map(own).collect()
}

#[test]
fn chapters_are_named_and_the_pages_around_them_are_not() {
    let sections = files(&[
        ("cover", &["Cover"]),
        ("one", &["Alder", "Birch"]),
        ("two", &["Cedar"]),
        ("after", &["Thanks"]),
    ]);
    let rows = [
        ("Title Page", None, "cover", 0),
        ("Also by the Ferryman", None, "cover", 40),
        ("THE. FERRY", None, "cover", 80),
        ("Prologue", None, "one", 0),
        ("The Birch", None, "one", begins(&sections, "one", "Birch")),
        ("The Cedar", None, "two", 0),
        ("At the river", Some(5), "two", 300),
        ("The Ferry", None, "two", 500),
        ("Acknowledgements", None, "after", 0),
        ("The Full Project Gutenberg\u{2122} License", None, "after", 60),
    ];
    let expected = [
        ("Prologue", None),
        ("The Birch", None),
        ("The Cedar", None),
        ("The Ferry", None),
    ];
    assert_eq!(names(&rows, &sections), named(&expected));
}

#[test]
fn numbers_that_start_again_are_told_apart_by_their_part() {
    let sections = files(&[("one", &["Alder", "Birch"]), ("two", &["Cedar", "Damson"])]);
    let (second, fourth) = (begins(&sections, "one", "Birch"), begins(&sections, "two", "Damson"));
    for (first, other, titles) in [
        ("Volume I", "Volume II", ["Chapter 1", "Chapter 2"]),
        ("I. The Valley", "II. The River", ["1", "2"]),
    ] {
        let rows = [
            (first, None, "one", 0),
            (titles[0], Some(0), "one", 0),
            (titles[1], Some(0), "one", second),
            (other, None, "two", 0),
            (titles[0], Some(3), "two", 0),
            (titles[1], Some(3), "two", fourth),
        ];
        let expected = [
            (titles[0], Some(first)),
            (titles[1], Some(first)),
            (titles[0], Some(other)),
            (titles[1], Some(other)),
        ];
        assert_eq!(names(&rows, &sections), named(&expected));
    }
}

#[test]
fn chapters_inside_one_heading_for_the_whole_book_are_named() {
    let sections = files(&[("one", &["Alder", "Birch", "Cedar"])]);
    let at = |name| begins(&sections, "one", name);
    let rows = [
        ("The Ferry", None, "one", 0),
        ("The Alder", Some(0), "one", 0),
        ("The Birch", Some(0), "one", at("Birch")),
        ("The Cedar", Some(0), "one", at("Cedar")),
    ];
    let expected = [("The Alder", None), ("The Birch", None), ("The Cedar", None)];
    assert_eq!(names(&rows, &sections), named(&expected));
}

#[test]
fn a_book_without_contents_has_no_names() {
    assert_eq!(Names::of(None, "The Ferry").every, []);
    let sections = files(&[("one", &["Alder"])]);
    assert_eq!(names(&[("Cover", None, "one", 0)], &sections), []);
}
