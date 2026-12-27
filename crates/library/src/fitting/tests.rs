use super::author::compare;
use super::*;

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

fn isbn(value: &str) -> Vec<Known> {
    vec![Known {
        kind: "isbn".to_owned(),
        value: value.to_owned(),
    }]
}

fn new(title: &str, authors: &[&str]) -> NewBook {
    NewBook {
        title: title.to_owned(),
        authors: owned(authors),
        ..NewBook::default()
    }
}

fn placed(title: &str, authors: &[&str], series: &str, number: f64) -> NewBook {
    NewBook {
        series: Some(series.to_owned()),
        number: Some(number),
        ..new(title, authors)
    }
}

fn book(id: &str, title: &str, authors: &[&str]) -> ShelfBook {
    ShelfBook {
        id: id.to_owned(),
        title: title.to_owned(),
        authors: owned(authors),
        ..ShelfBook::default()
    }
}

fn volume(id: &str, title: &str, author: &str, series: &str, number: f64) -> ShelfBook {
    ShelfBook {
        series: Some(series.to_owned()),
        number: Some(number),
        ..book(id, title, &[author])
    }
}

fn shelf(books: Vec<ShelfBook>, series: &[(&str, &str)]) -> Shelf {
    Shelf {
        books,
        series: series
            .iter()
            .map(|(id, name)| ShelfSeries {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
                library: None,
            })
            .collect(),
    }
}

fn river() -> Shelf {
    shelf(
        vec![
            volume("b1", "The Salt Door", "Mara Ellison", "s1", 1.0),
            volume("b2", "A Quiet Weir", "Mara Ellison", "s1", 2.0),
            book("b3", "Harbour Lights", &["Tomas Reed"]),
        ],
        &[("s1", "The River Gate")],
    )
}

fn fitted(new: &NewBook, shelf: &Shelf) -> Fit {
    fit(new, shelf, &Refused::new())
}

fn asked(fit: &Fit) -> Option<(About, Vec<&str>)> {
    fit.question.as_ref().map(|question| {
        let ids = question.candidates.iter().map(|candidate| candidate.id.as_str());
        (question.about, ids.collect())
    })
}

fn joined(fit: &Fit) -> Option<(&str, Option<f64>)> {
    fit.series
        .as_ref()
        .map(|joined| (joined.series.id.as_str(), joined.number))
}

fn edition(fit: &Fit) -> Option<&str> {
    fit.edition.as_ref().map(|edition| edition.id.as_str())
}

#[test]
fn the_next_book_of_a_series_joins_it() {
    for (series, author) in [
        ("The River Gate", "Mara Ellison"),
        ("River Gate", "Ellison, Mara"),
        ("THE RIVER GATE SERIES", "mara ellison"),
        ("River Gate Trilogy", "Mára Ellison"),
    ] {
        let found = fitted(&placed("The Lantern Road", &[author], series, 3.0), &river());
        assert_eq!(joined(&found), Some(("s1", Some(3.0))), "{series} by {author}");
        assert_eq!(asked(&found), None, "{series} by {author}");
        assert_eq!(edition(&found), None);
    }
}

#[test]
fn a_series_named_only_in_the_title_is_found() {
    for title in [
        "The River Gate 3",
        "The River Gate #3",
        "The River Gate, Book 3: The Lantern Road",
        "The River Gate Book Three",
        "River Gate Series, Vol. 3",
    ] {
        let found = fitted(&new(title, &["Mara Ellison"]), &river());
        assert_eq!(joined(&found), Some(("s1", Some(3.0))), "{title}");
    }
    for title in ["The River Gate", "The River Gate Cookbook 3", "Beyond the River Gate 3"] {
        let found = fitted(&new(title, &["Mara Ellison"]), &river());
        assert_eq!(joined(&found), None, "{title}");
    }
    let stranger = fitted(&new("The River Gate 3", &["Tomas Reed"]), &river());
    assert_eq!((joined(&stranger), asked(&stranger)), (None, None));
}

#[test]
fn a_doubtful_series_is_one_question() {
    let unsigned = fitted(&placed("The Lantern Road", &[], "The River Gate", 3.0), &river());
    assert_eq!(asked(&unsigned), Some((About::Series, vec!["s1"])));
    let initial = fitted(
        &placed("The Lantern Road", &["M. Ellison"], "The River Gate", 3.0),
        &river(),
    );
    assert_eq!(asked(&initial), Some((About::Series, vec!["s1"])));
    let longer = fitted(
        &placed("Weir Tales", &["Mara Ellison"], "River Gate Stories", 1.5),
        &river(),
    );
    assert_eq!(asked(&longer), Some((About::Series, vec!["s1"])));
    let taken = fitted(
        &placed("Another Door", &["Mara Ellison"], "The River Gate", 1.0),
        &river(),
    );
    assert_eq!(asked(&taken), Some((About::Series, vec!["s1"])));
    assert!(joined(&taken).is_none());
}

#[test]
fn two_series_of_one_name_are_told_apart_by_author() {
    let two = shelf(
        vec![
            volume("a1", "Kestrel", "Ines Moor", "s1", 1.0),
            volume("b1", "Granite", "Paul Quist", "s2", 1.0),
        ],
        &[("s1", "Northlight"), ("s2", "Northlight")],
    );
    let found = fitted(&placed("Osprey", &["Ines Moor"], "Northlight", 2.0), &two);
    assert_eq!(joined(&found), Some(("s1", Some(2.0))));
    let unsigned = fitted(&placed("Osprey", &[], "Northlight", 2.0), &two);
    assert_eq!(asked(&unsigned), Some((About::Series, vec!["s1", "s2"])));
    let third = fitted(&placed("Basalt", &["Ann Other"], "Northlight", 1.0), &two);
    assert_eq!((joined(&third), asked(&third)), (None, None));
}

#[test]
fn another_file_of_a_book_joins_it() {
    let one = shelf(vec![book("b1", "The Lantern Road", &["Mara Ellison"])], &[]);
    for (title, author) in [
        ("The Lantern Road", "Mara Ellison"),
        ("Lantern Road (EPUB)", "Ellison, Mara"),
        ("LANTERN ROAD", "Mara Ellison"),
    ] {
        assert_eq!(edition(&fitted(&new(title, &[author]), &one)), Some("b1"), "{title}");
    }
    for (title, authors) in [
        ("The Lantern Road: A Novel", &["Mara Ellison"][..]),
        ("The Lantern Road", &["M. Ellison"][..]),
        ("The Lantern Road", &[][..]),
    ] {
        let found = fitted(&new(title, authors), &one);
        assert_eq!(asked(&found), Some((About::Book, vec!["b1"])), "{title} {authors:?}");
        assert_eq!(edition(&found), None);
    }
    for (title, author) in [
        ("The Lantern Road", "Tomas Reed"),
        ("The Lantern Road", "Zoe Ellison"),
        ("The Lantern Road: Part Two", "Mara Ellison"),
        ("The Lantern Road: The Complete Collection", "Mara Ellison"),
        ("The Lantern Road 2", "Mara Ellison"),
        ("Summary of The Lantern Road", "Mara Ellison"),
    ] {
        let found = fitted(&new(title, &[author]), &one);
        assert_eq!((edition(&found), asked(&found)), (None, None), "{title} by {author}");
    }
}

#[test]
fn an_identifier_goes_before_names() {
    let mut there = book("b1", "The Lantern Road", &["Mara Ellison"]);
    there.identifiers = isbn("9780306406157");
    let one = shelf(vec![there], &[]);
    let with = |title: &str, authors: &[&str]| NewBook {
        identifiers: isbn("9780306406157"),
        ..new(title, authors)
    };
    assert_eq!(edition(&fitted(&with("The Lantern Road", &[]), &one)), Some("b1"));
    assert_eq!(
        edition(&fitted(&with("Lantern Rd", &["Mara Ellison"]), &one)),
        Some("b1")
    );
    let doubtful = fitted(&with("Knitting at Home", &["Someone Else"]), &one);
    assert_eq!(asked(&doubtful), Some((About::Book, vec!["b1"])));
    let mut french = with("The Lantern Road", &["Mara Ellison"]);
    french.language = Some("fr".to_owned());
    let mut english = one;
    english.books[0].language = Some("en-GB".to_owned());
    assert_eq!(asked(&fitted(&french, &english)), Some((About::Book, vec!["b1"])));
    french.language = Some("en-US".to_owned());
    assert_eq!(edition(&fitted(&french, &english)), Some("b1"));
}

#[test]
fn numbered_books_with_one_isbn_stay_apart() {
    let mut set = river();
    set.books[0].identifiers = isbn("9780306406157");
    let mut third = placed("The Lantern Road", &["Mara Ellison"], "The River Gate", 3.0);
    third.identifiers = isbn("9780306406157");
    let found = fitted(&third, &set);
    assert_eq!((edition(&found), asked(&found)), (None, None));
    assert_eq!(joined(&found), Some(("s1", Some(3.0))));
}

#[test]
fn a_title_that_is_only_a_number_needs_its_series() {
    let comics = shelf(
        vec![
            volume("k1", "Volume 1", "Ines Moor", "s1", 1.0),
            volume("m1", "Volume 1", "Ines Moor", "s2", 1.0),
        ],
        &[("s1", "Kestrel"), ("s2", "Marrow")],
    );
    let found = fitted(&placed("Volume 1", &["Ines Moor"], "Kestrel", 1.0), &comics);
    assert_eq!(edition(&found), Some("k1"));
    let loose = fitted(&new("Volume 1", &["Ines Moor"]), &comics);
    assert_eq!((edition(&loose), asked(&loose)), (None, None));
    let year = shelf(vec![book("y", "2071", &["Ines Moor"])], &[]);
    assert_eq!(edition(&fitted(&new("2071", &["Ines Moor"]), &year)), Some("y"));
}

#[test]
fn an_authors_name_is_written_as_the_library_writes_it() {
    let found = fitted(&new("Something New", &["Ellison, Mara"]), &river());
    assert_eq!(
        found.authors,
        [Renamed {
            from: "Ellison, Mara".to_owned(),
            to: "Mara Ellison".to_owned()
        }]
    );
    let written = owned(&["Ellison, Mara", "Ada Wren"]);
    assert_eq!(author::credits(&written, &found.authors), ["Mara Ellison", "Ada Wren"]);
    assert_eq!(author::credits(&written, &[]), written);
    let same = fitted(&new("Something New", &["Mara Ellison"]), &river());
    assert_eq!(same, Fit::default());
}

#[test]
fn a_shortened_name_is_asked_about_unless_the_series_settles_it() {
    let alone = fitted(&new("Something New", &["M. Ellison"]), &river());
    assert_eq!(asked(&alone), Some((About::Author, vec!["Mara Ellison"])));
    assert_eq!(alone.authors, []);
    let middle = placed("The Lantern Road", &["Mara Jane Ellison"], "The River Gate", 3.0);
    assert_eq!(asked(&fitted(&middle, &river())), Some((About::Series, vec!["s1"])));
    for other in ["Zoe Ellison", "Mara Ellis", "Mara Ellison-Reed", "T. Ellison"] {
        assert_eq!(
            fitted(&new("Something New", &[other]), &river()),
            Fit::default(),
            "{other}"
        );
    }
}

#[test]
fn suffixes_and_initials_keep_people_apart() {
    for (a, b, sure) in [
        ("J. R. Quillon", "J.R. Quillon", true),
        ("Quillon, J.R.", "J. R. Quillon", true),
        ("Mara K. Ellison", "Mara Kay Ellison", true),
        ("Mara Ellison (Author)", "Mara Ellison", true),
        ("John Quillon", "J. R. Quillon", false),
        ("Mara Ellison", "Mara K. Ellison", false),
        ("Tom Ellison Jr.", "Tom Ellison", false),
        ("Tom Ellison Jr.", "Tom Ellison Sr.", false),
        ("Mara Kay Ellison", "Mara Lee Ellison", false),
        ("Quillon", "J. R. Quillon", false),
    ] {
        assert_eq!(compare(a, b) >= SURE, sure, "{a} and {b}");
        assert_eq!(compare(a, b), compare(b, a), "{a} and {b}");
    }
}

#[test]
fn only_one_thing_is_ever_asked() {
    let mut library = river();
    library.books.push(book("b4", "The Lantern Road", &["Mara Ellison"]));
    let unsure = placed("The Lantern Road: A Novel", &["M. Ellison"], "River Gate Stories", 3.0);
    let found = fitted(&unsure, &library);
    assert_eq!(found.question.as_ref().map(|q| q.about), Some(About::Book));
    let only_series = fitted(&unsure, &river());
    assert_eq!(only_series.question.map(|q| q.about), Some(About::Author));
    let sure_beside = placed("The Lantern Road: A Novel", &["Mara Ellison"], "The River Gate", 3.0);
    let found = fitted(&sure_beside, &library);
    assert_eq!(asked(&found), Some((About::Book, vec!["b4"])));
    assert_eq!(joined(&found), Some(("s1", Some(3.0))));
}

#[test]
fn what_was_refused_is_not_offered_again() {
    let third = placed("The Lantern Road", &["Ellison, Mara"], "The River Gate", 3.0);
    let refused = Refused::from([
        (About::Series, "s1".to_owned()),
        (About::Author, "Mara Ellison".to_owned()),
    ]);
    assert_eq!(fit(&third, &river(), &refused), Fit::default());
    let again = new("Harbour Lights", &["Tomas Reed"]);
    assert_eq!(edition(&fitted(&again, &river())), Some("b3"));
    let refused = Refused::from([(About::Book, "b3".to_owned())]);
    assert_eq!(fit(&again, &river(), &refused), Fit::default());
}

#[test]
fn at_most_four_are_offered_best_first_in_any_order() {
    let mut books = (0..6)
        .map(|n| book(&format!("b{n}"), "Harbour Lights", &[]))
        .collect::<Vec<_>>();
    books.push(book("best", "Harbour Lights", &["T. Reed"]));
    let wanted = new("Harbour Lights", &["Tomas Reed"]);
    let first = fitted(&wanted, &shelf(books.clone(), &[]));
    assert_eq!(asked(&first), Some((About::Book, vec!["best", "b0", "b1", "b2"])));
    for turn in 1..books.len() {
        books.rotate_left(turn);
        assert_eq!(fitted(&wanted, &shelf(books.clone(), &[])), first);
    }
}

#[test]
fn two_equally_good_books_are_a_question() {
    let twice = shelf(
        vec![
            book("b1", "Harbour Lights", &["Tomas Reed"]),
            book("b2", "Harbour Lights", &["Tomas Reed"]),
        ],
        &[],
    );
    let found = fitted(&new("Harbour Lights", &["Tomas Reed"]), &twice);
    assert_eq!(asked(&found), Some((About::Book, vec!["b1", "b2"])));
}

#[test]
fn an_empty_or_strange_book_fits_nowhere() {
    for strange in [
        NewBook::default(),
        new("!!!", &["???"]),
        placed("", &[""], "", f64::NAN),
        placed("\u{202e}", &[","], "(((", f64::INFINITY),
    ] {
        assert_eq!(fitted(&strange, &river()), Fit::default(), "{strange:?}");
        assert_eq!(fitted(&strange, &Shelf::default()), Fit::default());
    }
}

#[test]
fn missing_and_double_numbers_are_told() {
    let books = [
        ("a", 1.0),
        ("b", 2.5),
        ("c", 4.0),
        ("c", 4.0),
        ("d", 6.0),
        ("e", 6.0),
        ("f", f64::NAN),
    ]
    .map(|(id, number)| volume(id, id, "Mara Ellison", "s1", number));
    let library = shelf(books.to_vec(), &[("s1", "The River Gate")]);
    assert_eq!(
        numbers(&library, "s1"),
        Numbers {
            missing: vec![2, 3, 5],
            double: vec![6.0]
        }
    );
    assert_eq!(numbers(&library, "s2"), Numbers::default());
    let years = shelf(
        vec![
            volume("a", "Spring", "Ines Moor", "s1", 1950.0),
            volume("b", "Autumn", "Ines Moor", "s1", 2020.0),
        ],
        &[],
    );
    assert_eq!(numbers(&years, "s1"), Numbers::default());
}

#[test]
fn a_book_is_never_compared_with_itself() {
    let again = NewBook {
        id: "b1".to_owned(),
        ..placed("The Salt Door", &["Mara Ellison"], "The River Gate", 1.0)
    };
    let found = fitted(&again, &river());
    assert_eq!(edition(&found), None);
    assert_eq!(found.series.map(|joined| joined.series.books), Some(1));
    let only = shelf(
        vec![volume("b1", "The Salt Door", "Mara Ellison", "s1", 1.0)],
        &[("s1", "The River Gate")],
    );
    assert_eq!(fitted(&again, &only), Fit::default());
}

#[test]
fn a_book_that_is_another_file_of_one_that_is_there_asks_nothing_more() {
    let unsure = NewBook {
        identifiers: isbn("9780306406157"),
        ..placed("The Salt Door", &["M. Ellison"], "River Gate Stories", 1.0)
    };
    let mut there = river();
    if let Some(first) = there.books.first_mut() {
        first.identifiers = isbn("9780306406157");
    }
    let found = fitted(&unsure, &there);
    assert_eq!((edition(&found), asked(&found)), (Some("b1"), None));
}

#[test]
fn a_record_backs_only_the_author_series_or_book_it_names_itself() {
    let named = |name: &str, authors: &[&str]| Candidate {
        name: name.to_owned(),
        authors: owned(authors),
        ..Candidate::default()
    };
    let record = placed("The Lantern Road", &["Ellison, Mara"], "The River Gate", 4.0);
    let backs = |about: About, candidate: &Candidate| Library::backs(&record, about, candidate);
    assert!(backs(About::Author, &named("Mara Ellison", &[])));
    assert!(!backs(About::Author, &named("M. Ellison", &[])));
    assert!(!backs(About::Author, &named("Martin Ellison", &[])));
    assert!(backs(About::Series, &named("The River Gate Saga", &["Mara Ellison"])));
    assert!(!backs(About::Series, &named("The River Gate", &["Otto Brandt"])));
    assert!(!backs(About::Series, &named("The Salt Coast", &["Mara Ellison"])));
    assert!(backs(About::Book, &named("Lantern Road", &["Mara Ellison"])));
    assert!(!backs(About::Book, &named("The Salt Door", &["Mara Ellison"])));
    let anonymous = new("The Lantern Road", &[]);
    assert!(!Library::backs(
        &anonymous,
        About::Book,
        &named("The Lantern Road", &["Mara Ellison"])
    ));
}
