use super::voice::spoken;
use super::*;
use crate::rules::ahead::Ahead;
use crate::rules::numbers::tests::{blocks, by_openings};
use crate::rules::returning::until;
use crate::rules::scope::ask_scope;
use serde_json::json;
use wordperch_content::contents::Contents;
use wordperch_core::reading::units;

#[path = "tests/chapters.rs"]
mod by_contents;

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
    let scope = ask_scope(sections, &blocks(sections), Some(place), &[]).unwrap();
    let last = scope.passages.len().checked_sub(1);
    until(&scope, last, place)
}

fn whole() -> Contents {
    let sections: Vec<(String, String)> = (1..=5).map(|number| chapter(number, "")).collect();
    by_openings(&sections)
}

fn here(limit: &Scope) -> Option<(&str, i32)> {
    limit.passages.last().map(|last| (last.href.as_str(), last.end))
}

fn round(limit: &Scope, kept: Kept<'_>, judges: bool, whose: &str) -> Round {
    let numbered = whole();
    super::round(
        &chapters(limit, kept, here(limit), ("The Lamps", Some(&numbered))),
        judges,
        whose,
    )
}

fn judging(limit: &Scope, said: &str) -> Option<Judging> {
    let numbered = whole();
    super::judging(
        &chapters(limit, Kept::default(), here(limit), ("The Lamps", Some(&numbered))),
        "The Lamps",
        said,
    )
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

fn by_path(told: &Told<Cited>) -> Kept<'_> {
    Kept {
        told: Some(told),
        ask: None,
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
    let round = round(&limit, Kept::default(), false, "one");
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

fn ending(paragraphs: &[&str]) -> String {
    let mut chapter = Vec::new();
    for text in paragraphs {
        let start = chapter.last().map_or(0, |before: &Passage| before.end + 2);
        let text = units(text);
        let end = start + int(text.len());
        let href = "c1".to_owned();
        chapter.push(Passage {
            chapter: 1,
            href,
            start,
            end,
            text,
        });
    }
    lines::ending(&chapter).unwrap().from.quote
}

#[test]
fn a_chapter_to_tell_shows_its_last_whole_paragraphs() {
    let long = "The ferry kept its hours that night. ".repeat(20);
    let long = long.trim_end();
    let some = "Tomas counted the lamps along the wall. ".repeat(5);
    let some = some.trim_end();
    let last = "“I leave it to you,” said Edith.";
    assert_eq!(
        ending(&["Chapter I", long, some, some, last]),
        [some, some, last].join("\n\n")
    );
    let cut = ending(&["Chapter I", long, last]);
    assert!(cut.starts_with("The ferry kept") && cut.ends_with(last), "{cut}");
    assert!((300..=600).contains(&cut.len()), "{}", cut.len());
    assert_eq!(
        ending(&["Chapter I", some, last]),
        [some, last].join("\n\n"),
        "no heading"
    );
}

#[test]
fn a_voice_is_the_one_the_book_names_and_nobody_else_is_in_the_passage() {
    let limit = read(&story(), ("c4", 600));
    for seed in 0..40 {
        let round = round(&limit, Kept::default(), false, &format!("place {seed}"));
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
    let round = round(&read(&sections, ("c4", 600)), Kept::default(), false, "one");
    assert_eq!(of(&round, Kind::Voice), Vec::<&Question>::new());
    assert_eq!(of(&round, Kind::Place).len(), 2);
}

#[test]
fn a_place_is_a_line_the_book_has_once() {
    let limit = read(&story(), ("c4", 600));
    for seed in 0..20 {
        let round = round(&limit, Kept::default(), false, &format!("place {seed}"));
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
        let round = round(&limit, Kept::default(), false, &format!("place {seed}"));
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
    let first = round(&limit, Kept::default(), false, "one");
    assert_eq!(first, round(&limit, Kept::default(), false, "one"));
    assert_ne!(first.round, round(&limit, Kept::default(), false, "two").round);
    assert_ne!(
        first.round,
        round(&limit, by_path(&told(&limit, PATH)), false, "one").round
    );
}

#[test]
fn the_order_is_the_catch_ups_own_and_never_already_right() {
    let limit = read(&story(), ("c4", 600));
    let told = told(&limit, PATH);
    for seed in 0..20 {
        let round = round(&limit, by_path(&told), false, &format!("place {seed}"));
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
        let round = round(&limit, by_path(&told(&limit, path)), false, "one");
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
    let round = round(&read(&sections, ("c4", 600)), Kept::default(), false, "one");
    let places = of(&round, Kind::Place);
    assert_eq!(places.len(), 2);
    assert_ne!(places[0].from.spot.chapter, places[1].from.spot.chapter);
}

#[test]
fn too_little_read_asks_nothing() {
    let sections = story();
    let early = round(&read(&sections, ("c1", 200)), Kept::default(), false, "one");
    assert_eq!(early.questions, []);
    let nothing = round(&Scope::default(), Kept::default(), false, "one");
    assert_eq!((nothing.questions, nothing.chapters), (Vec::new(), Vec::new()));
}

#[test]
fn a_kept_question_is_asked_instead_of_the_plain_one_and_its_points_stay_out() {
    let limit = read(&story(), ("c4", 600));
    let points = told(&limit, &[PATH[1], PATH[2]]).path;
    let ask = Ask {
        text: "Why does Tomas hide the oar?".to_owned(),
        points: points.clone(),
    };
    let kept = Kept {
        told: None,
        ask: Some(&ask),
    };
    let round = round(&limit, kept, true, "one");
    let words = of(&round, Kind::Words)[0];
    assert_eq!(words.prompt.as_deref(), Some("Why does Tomas hide the oar?"));
    assert_eq!((words.chapter, words.judged), (None, Some(true)));
    assert_eq!(words.from, points[0].from[0]);
    let said = serde_json::to_string(&round).unwrap();
    assert!(points.iter().all(|point| !said.contains(&point.text)), "{said}");
    assert_ne!(round.round, self::round(&limit, Kept::default(), true, "one").round);
}

#[test]
fn a_judged_point_may_use_the_readers_own_names_but_never_the_books_later_ones() {
    let sections = story();
    let limit = read(&sections, ("c4", 600));
    let said = "Aragorn lost his oar, and somebody hid it.";
    let numbered = whole();
    let chapters = chapters(&limit, Kept::default(), here(&limit), ("The Lamps", Some(&numbered)));
    let judging = judging(&limit, said).unwrap();
    assert!(judging.passages.iter().all(|passage| passage.chapter == 3));
    let at = judging
        .passages
        .iter()
        .position(|one| string(&one.text).contains("broken oar"));
    let point = |text: &str| json!({"text": text, "passages": [at.unwrap() + 1], "quote": "Tomas found the broken oar", "covered": true});
    let texts: Vec<String> = limit.passages.iter().map(|one| string(&one.text)).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let ahead = Ahead::new(&texts, &[sections[4].1.as_str()]);
    let answer = json!({"points": [
        point("Tomas finds the oar, not Aragorn"),
        point("Tomas hides the oar"),
        point("The oar went to Legolas"),
        point("Tomas gets married"),
    ]});
    let judged = judged(&chapters, &ahead, &judging, said, &answer).unwrap();
    let covered: Vec<&str> = judged.covered.iter().map(|point| point.text.as_str()).collect();
    assert_eq!(
        covered[..2],
        ["Tomas finds the oar, not Aragorn", "Tomas hides the oar"]
    );
    assert!(!covered.contains(&"The oar went to Legolas"));
    let one = json!({"points": [point("Tomas hides the oar")]});
    assert_eq!(
        super::judged(&chapters, &ahead, &judging, said, &one),
        None,
        "one point is no answer"
    );
}

#[test]
fn a_very_long_chapter_is_judged_by_how_it_begins_and_ends() {
    let mut sections = story();
    let middle: Vec<String> = (0..200).map(|at| format!("Line {at}. {FILLER}\n")).collect();
    let middle = middle.concat();
    sections[2].1 = format!("Chapter 3: The Third Lamp\n{middle}Tomas hid the oar at the very end.\n");
    let judging = judging(&read(&sections, ("c4", 600)), "An oar.").unwrap();
    let units: usize = judging.passages.iter().map(|passage| passage.text.len()).sum();
    assert!(units <= 24_000, "{units}");
    assert!(judging.prompt.contains("Line 0.") && judging.prompt.contains("at the very end"));
    assert!(!judging.prompt.contains("Line 100."));
    assert!(judging.passages.is_sorted_by_key(|passage| passage.start));
}
