use std::collections::HashMap;

use super::voice::spoken;
use super::*;
use crate::rules::returning::until;
use crate::rules::scope::ask_scope;
use wordperch_core::reading::units;

const FILLER: &str = "The rain went on and nobody in the valley could remember a longer autumn than that one. \
The river rose a little every night, and in the morning the men walked down to look at the marks on the old post. \
Bread was dear, the road was soft, and most of the talk was about boots, and lamps, and whether the ferry would run.";

fn chapter(number: usize, scene: &str) -> (String, String) {
    let opening = format!(
        "Chapter {number}: The {} Lamp",
        ["First", "Second", "Third", "Fourth", "Fifth"][number - 1]
    );
    let text = format!("{opening}\n{FILLER}\n{FILLER}\n{FILLER}\n{scene}\nThe lamps went out one by one that night.\n");
    (format!("c{number}"), text)
}

fn story() -> Vec<(String, String)> {
    let talk = "“You will never see that ferry again, I think,” said Nora. She turned away.\n\
“I shall see it before the week is out!” cried Tomas.\n\
“Then somebody had better mend the rope tonight,” Edda said.\n\
“Nobody has asked me about the rope at all,” said Nora.\n\
“We are asking you about the rope this minute,” Tomas said.\n\
“Hush, both of you, and listen to the river,” said Edda.";
    vec![
        chapter(
            1,
            "Nora carried the brass lantern up to the mill at Harrowgate before supper.",
        ),
        chapter(2, talk),
        chapter(
            3,
            "Tomas found the broken oar under the bridge at Pellworth and hid it.",
        ),
        chapter(
            4,
            "Edda told the magistrate everything she knew about the missing ferry.",
        ),
        chapter(
            5,
            "Nora married the magistrate in the end, and Tomas drowned at Harrowgate.",
        ),
    ]
}

fn read(sections: &[(String, String)], place: (&str, i32)) -> Scope {
    let scope = ask_scope(sections, &HashMap::new(), Some(place), &[]).unwrap();
    let last = scope.passages.len().checked_sub(1);
    until(&scope, last, place)
}

fn lit(question: &Question) -> String {
    let quote = units(&question.from.quote);
    let lit = question.lit.unwrap();
    string(&quote[usize::try_from(lit.start).unwrap()..usize::try_from(lit.end).unwrap()])
}

fn of(round: &Round, kind: Kind) -> Vec<&Question> {
    round
        .questions
        .iter()
        .filter(|question| question.kind == kind)
        .collect()
}

fn told(limit: &Scope, path: &[(&str, &str)]) -> Told<Cited> {
    let line = |(text, words): &(&str, &str)| {
        let words = units(words);
        let (passage, at) = limit
            .passages
            .iter()
            .find_map(|passage| Some((passage, super::super::text::index_of(&passage.text, &words)?)))
            .unwrap();
        let start = passage.start + int(at);
        Line {
            text: (*text).to_owned(),
            from: vec![Cited {
                spot: Spot {
                    chapter: passage.chapter,
                    href: passage.href.clone(),
                    start,
                    end: start + int(words.len()),
                },
                quote: string(&words),
            }],
        }
    };
    let path: Vec<Line<Cited>> = path.iter().map(line).collect();
    Told {
        short: None,
        now: path[0].clone(),
        open: Vec::new(),
        present: Vec::new(),
        ideas: false,
        path,
    }
}

const PATH: &[(&str, &str)] = &[
    ("Nora brings the lantern to the mill.", "Nora carried the brass lantern"),
    ("They argue about the ferry.", "You will never see that ferry again"),
    ("Tomas hides the oar.", "Tomas found the broken oar"),
];

#[test]
fn a_story_gives_a_voice_a_place_and_a_chapter_to_tell() {
    let limit = read(&story(), ("c4", 600));
    let round = round(&limit, None, "one");
    let kinds: Vec<Kind> = round.questions.iter().map(|question| question.kind).collect();
    assert_eq!(kinds, [Kind::Voice, Kind::Place, Kind::Words]);
    let ids: Vec<&str> = round.questions.iter().map(|question| question.id.as_str()).collect();
    assert_eq!(ids, ["q1", "q2", "q3"]);
    let titles: Vec<Option<&str>> = round.chapters.iter().map(|one| one.title.as_deref()).collect();
    assert_eq!(titles[..2], [Some("The First Lamp"), Some("The Second Lamp")]);
    assert_eq!(round.chapters.len(), 4);
    let words = of(&round, Kind::Words)[0];
    assert_eq!(
        (words.chapter, words.judged, &words.prompt),
        (Some(3), Some(false), &None)
    );
    assert_eq!(words.from.spot.chapter, 3);
}

#[test]
fn a_voice_is_the_one_the_book_names_and_nobody_else_is_in_the_passage() {
    let limit = read(&story(), ("c4", 600));
    for seed in 0..40 {
        let round = round(&limit, None, &format!("place {seed}"));
        let voice = of(&round, Kind::Voice)[0];
        let right = voice
            .choices
            .iter()
            .find(|choice| choice.id == voice.answer[0])
            .unwrap();
        assert_eq!((voice.choices.len(), voice.answer.len()), (3, 1));
        for choice in &voice.choices {
            assert_eq!(
                voice.from.quote.contains(&choice.text),
                choice.id == right.id,
                "{voice:?}"
            );
        }
        let line = lit(voice);
        let sources = [
            ("You will never see that ferry again, I think", "Nora"),
            ("I shall see it before the week is out!", "Tomas"),
            ("Then somebody had better mend the rope tonight", "Edda"),
            ("Nobody has asked me about the rope at all", "Nora"),
            ("We are asking you about the rope this minute", "Tomas"),
            ("Hush, both of you, and listen to the river", "Edda"),
        ];
        assert!(
            sources.contains(&(line.as_str(), right.text.as_str())),
            "{line} {}",
            right.text
        );
    }
}

#[test]
fn the_speaker_is_read_only_from_a_plain_tag() {
    let by = |text: &str| {
        spoken(0, &units(text))
            .into_iter()
            .map(|one| one.by.shown)
            .collect::<Vec<_>>()
    };
    assert_eq!(by("“Come in,” said Mrs. Hill."), ["Mrs. Hill"]);
    assert_eq!(
        by("\"Come in,\" said Lady Catherine de Bourgh, \"and sit.\""),
        ["Lady Catherine de Bourgh"]
    );
    assert_eq!(by("‘It’s late,’ Tom said."), ["Tom"]);
    assert_eq!(by("«Come in!» cried Ann-Marie."), ["Ann-Marie"]);
    assert_eq!(by("“Come in,” said Kitty and Lydia."), Vec::<String>::new());
    assert_eq!(by("“Come in,” said Jane’s mother."), Vec::<String>::new());
    assert_eq!(by("“Come in,” said the captain."), Vec::<String>::new());
    assert_eq!(by("“Come in,” said Mamma."), Vec::<String>::new());
    assert_eq!(by("“Come in!” Tom said nothing more."), Vec::<String>::new());
    assert_eq!(by("She read the word “ferry” said Tom."), Vec::<String>::new());
}

#[test]
fn one_person_never_stands_there_under_two_names() {
    let talk = "“You will never see that ferry again,” said Nora.\n\
“I shall see it before the week is out!” cried Hill.\n\
“Nobody has asked me about the rope at all,” said Nora.\n\
“We are asking you about the rope this minute,” said Hill.\n\
“Hush, both of you, and listen to the river,” said Miss Hill.\n\
“I have been listening to it for a whole week,” said Miss Hill.";
    let mut sections = story();
    sections[0] = chapter(1, "Nora Hill carried the brass lantern up to the mill at Harrowgate.");
    sections[1] = chapter(2, talk);
    let round = round(&read(&sections, ("c4", 600)), None, "one");
    assert_eq!(of(&round, Kind::Voice), Vec::<&Question>::new());
    assert_eq!(of(&round, Kind::Place).len(), 2);
}

#[test]
fn a_place_is_a_line_the_book_has_once() {
    let limit = read(&story(), ("c4", 600));
    for seed in 0..20 {
        let round = round(&limit, None, &format!("place {seed}"));
        let place = of(&round, Kind::Place)[0];
        assert!(place.choices.is_empty() && place.answer.is_empty());
        let line = units(&lit(place));
        let holds: Vec<i32> = limit
            .passages
            .iter()
            .filter(|passage| super::super::text::contains(&passage.text, &line))
            .map(|passage| passage.chapter)
            .collect();
        assert_eq!(holds, [place.from.spot.chapter]);
    }
}

#[test]
fn nothing_after_the_place_is_ever_asked() {
    let sections = story();
    let offset = 600;
    let limit = read(&sections, ("c4", offset));
    for seed in 0..60 {
        let round = round(&limit, None, &format!("place {seed}"));
        assert!(round.chapters.iter().all(|chapter| chapter.number <= 4));
        for question in &round.questions {
            let spot = &question.from.spot;
            assert!(
                spot.href != "c5" && (spot.href != "c4" || spot.end <= offset),
                "{question:?}"
            );
        }
        let said = serde_json::to_string(&round).unwrap();
        assert!(
            !said.contains("married") && !said.contains("drowned") && !said.contains("Fifth"),
            "{said}"
        );
    }
}

#[test]
fn the_same_place_asks_the_same() {
    let limit = read(&story(), ("c4", 600));
    let first = round(&limit, None, "one");
    assert_eq!(first, round(&limit, None, "one"));
    assert_ne!(first.round, round(&limit, None, "two").round);
    assert_ne!(first.round, round(&limit, Some(&told(&limit, PATH)), "one").round);
}

#[test]
fn the_order_is_the_catch_ups_own_and_never_already_right() {
    let limit = read(&story(), ("c4", 600));
    let told = told(&limit, PATH);
    for seed in 0..20 {
        let round = round(&limit, Some(&told), &format!("place {seed}"));
        let order = &round.questions[0];
        assert_eq!(order.kind, Kind::Order);
        let text = |id: &String| {
            let choice = order.choices.iter().find(|choice| choice.id == *id).unwrap();
            choice.text.as_str()
        };
        let right: Vec<&str> = order.answer.iter().map(text).collect();
        assert_eq!(right, PATH.iter().map(|(text, _)| *text).collect::<Vec<_>>());
        assert_ne!(order.answer, ["a", "b", "c"]);
        assert!(order.choices.iter().all(|choice| choice.chapter.is_some()));
    }
}

#[test]
fn a_path_out_of_order_or_from_one_passage_is_not_asked() {
    let limit = read(&story(), ("c4", 600));
    let backwards: Vec<(&str, &str)> = PATH.iter().rev().copied().collect();
    let twice = [
        PATH[0],
        PATH[1],
        ("They still argue.", "You will never see that ferry again"),
    ];
    for path in [&backwards[..], &twice[..], &PATH[..2]] {
        let round = round(&limit, Some(&told(&limit, path)), "one");
        assert_eq!(of(&round, Kind::Order), Vec::<&Question>::new());
    }
}

#[test]
fn a_book_without_speakers_gets_two_places_from_different_chapters() {
    let mut sections = story();
    sections[1] = chapter(
        2,
        "The parish of Pellworth voted for a new ferry on the first of March.",
    );
    let round = round(&read(&sections, ("c4", 600)), None, "one");
    let places = of(&round, Kind::Place);
    assert_eq!(places.len(), 2);
    assert_ne!(places[0].from.spot.chapter, places[1].from.spot.chapter);
}

#[test]
fn too_little_read_asks_nothing() {
    let sections = story();
    let early = round(&read(&sections, ("c1", 200)), None, "one");
    assert_eq!(early.questions, []);
    let nothing = round(&Scope::default(), None, "one");
    assert_eq!((nothing.questions, nothing.chapters), (Vec::new(), Vec::new()));
}
