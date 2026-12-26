use super::*;

fn people(chapters: &[&str]) -> Vec<(String, usize)> {
    let read = (1..).zip(chapters).map(|(chapter, text)| Passage {
        chapter,
        href: format!("c{chapter}.xhtml"),
        start: 0,
        end: i32::try_from(text.encode_utf16().count()).unwrap(),
        text: text.encode_utf16().collect(),
    });
    let scope = Scope {
        up_to: Some(i32::try_from(chapters.len()).unwrap()),
        numbered: true,
        passages: read.collect(),
        notes: Vec::new(),
    };
    let cast = Cast::new(&scope);
    let people = cast.people.iter();
    people.map(|one| (one.name.shown.clone(), one.mentions.len())).collect()
}

fn names(chapters: &[&str]) -> Vec<String> {
    people(chapters).into_iter().map(|(name, _)| name).collect()
}

const NORA: &str = "Nora laughed at the river.\n“Nobody crosses tonight,” said Nora.\nNora went home.";

const VANE: &str = "Mr. Vane kept the ferry.\nMr. Vane slept badly.\n“Rain again,” said Mr. Vane.\n\
    Mr. Vane coughed.\nA letter came for Nora Vane.\nMr. Vane sat down.";

#[test]
fn someone_certain_early_on_never_vanishes_later() {
    assert_eq!(names(&[NORA]), ["Nora"]);
    assert_eq!(names(&[NORA, VANE]), ["Mr. Vane", "Nora"]);
    assert_eq!(names(&[VANE]), ["Mr. Vane"]);
}

#[test]
fn someone_often_spoken_of_is_a_person_by_their_title() {
    let gossip = |times| "“I must call on Mrs. Long again,” she said.\n".repeat(times);
    assert_eq!(names(&[&gossip(9)]), Vec::<String>::new());
    assert_eq!(people(&[&gossip(10)]), [("Mrs. Long".to_owned(), 10)]);
}

#[test]
fn someone_often_named_is_a_person_when_the_text_gives_their_initial() {
    let cited = |first: &str| {
        let more = "It was first described by Barrande in a paper on shells.\n".repeat(8);
        format!("The bed was found by {first}Barrande.\nIt was seen again by {first}Barrande.\n{more}")
    };
    assert_eq!(people(&[&cited("M. ")]), [("Barrande".to_owned(), 10)]);
    assert_eq!(names(&[&cited("")]), Vec::<String>::new());
}

#[test]
fn a_mother_and_her_daughter_are_two_when_the_text_says_who_was_spoken_to() {
    let party = "“You began the evening well, Edda,” said Mrs. Hill to Miss Lock.\n\
Edda smiled. She sat down.\nEdda yawned. She was tired.\nEdda went home. She slept.\n\
        Edda Lock was her whole name.\nLady Lock yawned.\nLady Lock slept.\nLady Lock woke.";
    assert_eq!(names(&[party]), ["Edda", "Lady Lock"]);
}

#[test]
fn a_small_word_in_a_last_name_does_not_make_two_people() {
    let text = "Miss de Bourgh was pale.\nMiss De Bourgh smiled.\nThey bowed to Miss de Bourgh.";
    assert_eq!(people(&[text]), [("Miss de Bourgh".to_owned(), 3)]);
}

#[test]
fn half_of_a_last_name_is_nobody() {
    let whole = "We know that Geoffroy St. Hilaire has remarked this.\n".repeat(4);
    assert_eq!(names(&[&whole]), Vec::<String>::new());
    let plain = "We know that Barrande has remarked this.\n".repeat(4);
    assert_eq!(names(&[&plain]), ["Barrande"]);
}
