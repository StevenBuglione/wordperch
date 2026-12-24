use super::title::{clean, is_file_name};
use super::{Contents, Heading, MAX_ENTRIES, MAX_TITLE, PageMark, Shared};

fn heading(title: &str, parent: Option<usize>, place: Option<(usize, usize)>) -> Heading {
    Heading {
        title: title.to_owned(),
        parent,
        place,
    }
}

fn read(headings: Vec<Heading>) -> Contents {
    let sections = ["a", "b", "c", "d"].map(str::to_owned).to_vec();
    Contents::new(sections, headings, Shared::Deepest)
}

fn title(contents: &Contents, href: &str) -> Option<String> {
    contents.name_of(href).map(|e| e.title.clone())
}

#[test]
fn a_title_loses_markup_and_hidden_characters_and_keeps_its_words() {
    for (raw, wanted) in [
        ("  Salt\n &  Rope ", Some("Salt & Rope")),
        ("<b>Bold</b> <i class=\"x\">words</i>", Some("Bold words")),
        ("One<br/>Two", Some("One Two")),
        ("Option<T> and a < b", Some("Option<T> and a < b")),
        ("A<b", Some("A<b")),
        ("\u{202e}abc\u{200b}\u{feff}\u{7}\u{ad}", Some("abc")),
        ("می\u{200c}خواهم", Some("می\u{200c}خواهم")),
        ("第一章", Some("第一章")),
        ("7", Some("7")),
        ("* * *", None),
        ("", None),
    ] {
        assert_eq!(clean(raw).as_deref(), wanted, "{raw:?}");
    }
}

#[test]
fn a_long_title_is_cut_between_characters() {
    let cut = clean(&"\u{1f6a2}a".repeat(300)).unwrap();
    assert!(cut.encode_utf16().count() <= MAX_TITLE);
    assert!(cut.chars().all(|c| c == '\u{1f6a2}' || c == 'a'));
}

#[test]
fn only_made_up_file_names_are_refused() {
    for (title, href, made) in [
        ("ch01", "text/ch01.xhtml", true),
        ("index_split_003", "index_split_003.html", true),
        ("part0004.html", "x.xhtml", true),
        ("Preface", "preface.xhtml", false),
        ("1984", "1984.xhtml", false),
        ("Node.js", "node.xhtml", false),
    ] {
        assert_eq!(is_file_name(title, href), made, "{title}");
    }
}

#[test]
fn a_part_without_a_link_begins_where_its_first_chapter_does() {
    let read = read(vec![
        heading("Part One", None, None),
        heading("Book A", Some(0), None),
        heading("Salt", Some(1), Some((1, 0))),
        heading("Rope", Some(1), Some((2, 0))),
        heading("Nothing here", None, None),
    ]);
    let rows: Vec<_> = read
        .entries()
        .iter()
        .map(|e| (e.title.as_str(), e.depth, e.href.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("Part One", 0, "b"),
            ("Book A", 1, "b"),
            ("Salt", 2, "b"),
            ("Rope", 2, "c")
        ]
    );
    assert_eq!(title(&read, "b").as_deref(), Some("Salt"));
}

#[test]
fn an_entry_in_the_middle_of_a_file_does_not_name_the_file() {
    let read = read(vec![
        heading("Start", None, Some((0, 0))),
        heading("Late", None, Some((1, 900))),
        heading("Later", None, Some((1, 1800))),
    ]);
    assert_eq!(title(&read, "b"), None);
    let at = |href, offset| read.at(href, offset).map(|e| e.title.as_str());
    assert_eq!(at("b", 0), Some("Start"));
    assert_eq!(at("b", 900), Some("Late"));
    assert_eq!(at("d", 5), Some("Later"));
    assert_eq!(at("nowhere", 5), None);
}

#[test]
fn a_place_before_the_first_entry_has_no_name() {
    let read = read(vec![heading("Start", None, Some((1, 0)))]);
    assert_eq!(read.at("a", 10), None);
    assert_eq!(read.name_of("a"), None);
}

#[test]
fn a_name_most_entries_share_says_nothing_and_is_left_out() {
    let same = |n| (0..n).map(|i| heading("Chapter", None, Some((i, 0))));
    assert!(read(same(3).collect()).is_empty());
    let read = read(same(3).chain([heading("The end", None, Some((3, 0)))]).collect());
    assert_eq!(read.entries().len(), 1);
    assert_eq!(title(&read, "d").as_deref(), Some("The end"));
}

#[test]
fn a_parent_whose_name_is_unusable_lifts_its_children() {
    let read = read(vec![
        heading("* * *", None, Some((0, 0))),
        heading("Salt", Some(0), Some((0, 0))),
        heading("Rope", None, Some((1, 0))),
    ]);
    assert!(read.entries().iter().all(|e| e.depth == 0));
}

#[test]
fn the_number_of_entries_is_limited() {
    let read = read(
        (0..9000)
            .map(|i| heading(&format!("Entry {i}"), None, Some((0, i))))
            .collect(),
    );
    assert_eq!(read.entries().len(), MAX_ENTRIES);
}

#[test]
fn pages_are_named_by_the_first_bookmark_on_them() {
    let places: Vec<(String, usize)> = [("p1", 0), ("p1", 700), ("p2", 0)]
        .map(|(h, o)| (h.to_owned(), o))
        .to_vec();
    let mark = |title: &str, parent, page| PageMark {
        title: title.to_owned(),
        parent,
        page,
    };
    let read = Contents::paged(
        &places,
        vec![
            mark("Part One", None, Some(0)),
            mark("Salt", Some(0), Some(0)),
            mark("Rope", Some(0), Some(1)),
            mark("Past the end", None, Some(40)),
        ],
    );
    assert_eq!(title(&read, "p1").as_deref(), Some("Part One"));
    assert_eq!(read.at("p1", 700).map(|e| e.title.as_str()), Some("Rope"));
    assert_eq!(read.entries().len(), 3);
    let kept: Contents = serde_json::from_str(&serde_json::to_string(&read).unwrap()).unwrap();
    assert_eq!(kept, read);
}
