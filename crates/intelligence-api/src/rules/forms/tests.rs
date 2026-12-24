use super::super::ahead::{Ahead, Met, Past};

const READ: &str = "Mr. and Mrs. Bennet had five daughters. Jane Bennet was the eldest. Miss Lucas called. Miss Bennet smiled. \
    Charlotte Lucas sat with Elizabeth. Mr. Collins bowed to Mrs. Lucas, and Mrs. Philips laughed. Will he stay? \
    Lady Catherine de Bourgh wrote to Mr. Collins's friend. It was Sir William who spoke. Did they hear him?";
const AHEAD: &str = "Mrs. Collins welcomed them at the door. Mrs. Wickham wept for Jane.";

fn judged(read: &str, later: &str, told: &str) -> Option<Past> {
    let read = [read];
    let ahead = Ahead::new(&read, &[later]);
    ahead.judge(&Met::new(&read, &[], Some(1)), &[], told).err()
}

#[test]
fn a_new_form_of_a_known_name_is_found() {
    for (told, name) in [
        ("Elizabeth hasn't told Mrs. Collins.", "mrs collins"),
        ("Mrs. Collins is at home.", "mrs collins"),
        ("Mrs Collins’s house is small.", "mrs collins"),
        ("Mr. and Mrs. Collins bowed.", "mrs collins"),
        ("Mrs. Charlotte Collins laughed.", "mrs collins"),
    ] {
        assert_eq!(judged(READ, AHEAD, told), Some(Past::Name(name.into())), "{told}");
    }
    for (told, name) in [
        ("Charlotte Collins sits with Elizabeth.", "charlotte collins"),
        ("Did Elizabeth Collins hear him?", "elizabeth collins"),
        ("It is about Lady Lucas.", "lady lucas"),
        ("Sir Collins spoke.", "sir collins"),
    ] {
        assert_eq!(judged(READ, AHEAD, told), Some(Past::Form(name.into())), "{told}");
    }
}

#[test]
fn names_the_reader_has_met_pass() {
    for told in [
        "Mr. and Mrs. Bennet have five daughters.",
        "Mr. Bennet laughed. Mrs. Bennet didn't.",
        "Miss Jane Bennet is the eldest.",
        "Did Mr. Collins bow? Charlotte is sure of it. Jane isn't.",
        "Will Jane stay with Elizabeth?",
        "Lady Catherine wrote to Mr. Collins.",
        "Lady Catherine de Bourgh is Mr. Collins's friend.",
        "Sir William, Charlotte and Jane heard him.",
        "She saw Jane. Collins bowed.",
        "Perhaps Charlotte knows Mrs. Philips’s mind.",
        "Mr. Collins and Charlotte Lucas sat with Miss Bennet.",
    ] {
        assert_eq!(judged(READ, AHEAD, told), None, "{told}");
    }
}

#[test]
fn a_name_the_reader_said_or_a_finished_book_is_not_held_back() {
    let ahead = Ahead::new(&[READ], &[AHEAD]);
    let met = Met::new(&[READ], &["Who is Mrs. Collins?"], Some(1));
    assert_eq!(ahead.judge(&met, &[], "Mrs. Collins is at home."), Ok(()));
    assert_eq!(
        judged(READ, "", "Mrs. Collins is at home."),
        None,
        "nothing is left to read"
    );
}

#[test]
fn a_language_that_writes_nouns_large_is_checked_by_title() {
    let read = "Herr Kästner sah das Haus. Frau Lenz und Karla Lenz gingen durch den Garten. Der Garten war still. ";
    let read = read.repeat(30);
    let later = "Frau Kästner kam nach Hause.";
    assert_eq!(judged(&read, later, "Der Garten von Herr Kästner ist still."), None);
    assert_eq!(judged(&read, later, "Karla sah das Haus Lenz."), None);
    let form = Some(Past::Name("frau kästner".into()));
    assert_eq!(judged(&read, later, "Frau Kästner sah das Haus."), form);
}
