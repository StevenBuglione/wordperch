use std::collections::BTreeMap;

use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::format::ChoiceKind;
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::{Because, Change, Kept, Language, Shown, Turns};

use crate::examples::told;
use crate::library::{MadeUp, SUNDAY, asked, pressed, row, text};
use crate::{file, made};

fn sentence(file: &str, chosen: &BTreeMap<String, Value>, language: Language) -> String {
    let creation = Made::read(file).unwrap();
    let words = Made::chosen_words(&creation, chosen, &[], language);
    let plain = Made::plain(&creation, &words, language);
    told(plain.rules.first().or_else(|| plain.shows.first()).unwrap())
}

#[test]
fn every_word_shown_as_changeable_can_be_changed() {
    for name in [
        "sunday-pick",
        "morning-line",
        "nearly-done",
        "year-of-books",
        "waited-long",
    ] {
        let creation = made(name);
        let chosen = Made::starts(&creation);
        let plain = Made::plain(&creation, &BTreeMap::new(), Language::English);
        for place in plain
            .rules
            .iter()
            .chain(&plain.shows)
            .flatten()
            .filter_map(|said| said.change.as_ref())
        {
            let turn = Made::turn(file(name), &chosen, place, Language::English);
            let turn = turn.unwrap_or_else(|| panic!("{name}: {place}"));
            let values: Vec<String> = match turn.turns {
                Turns::One(options) => {
                    let now = options.iter().filter(|option| option.value == turn.now).count();
                    assert_eq!(now, 1, "{name}: {place} is now {}", turn.now);
                    options.into_iter().map(|option| option.value).collect()
                }
                Turns::Clock => vec!["06:45".to_owned()],
                Turns::Own(_) => vec!["anything".to_owned()],
            };
            for value in values {
                let mut chosen = chosen.clone();
                let turned = Made::turned(file(name), &mut chosen, place, &value).unwrap();
                let again = Made::turn(&turned, &chosen, place, Language::English).unwrap();
                assert_eq!(again.now, value, "{name}: {place}");
            }
        }
    }
}

#[test]
fn a_changed_word_changes_the_sentence_and_nothing_else() {
    let mut chosen = Made::starts(&made("sunday-pick"));
    let mut own = file("sunday-pick").to_owned();
    for (place, value) in [
        ("rules.pick.when.0.time.day", "saturday"),
        ("rules.pick.when.0.time.at", "10:00"),
        ("rules.pick.work.tonight.pick.count", "2"),
        ("choices.evening", "120"),
    ] {
        own = Made::turned(&own, &mut chosen, place, value).unwrap();
    }
    assert_eq!(
        sentence(&own, &chosen, Language::English),
        "Every [Saturday] at [10 am] it picks [two] of [your books] you haven’t started, at most [2 hours] long, \
         never the same one twice, and sends you a message."
    );
    let daily = Made::turned(&own, &mut chosen, "rules.pick.when.0.time.day", "every-day").unwrap();
    assert!(sentence(&daily, &chosen, Language::Spanish).starts_with("Cada [día] a [las 10:00] elige [dos]"));
}

#[test]
fn a_word_takes_only_what_fits_it() {
    let refused = |place: &str, value: &str| {
        let mut chosen = Made::starts(&made("sunday-pick"));
        Made::turned(file("sunday-pick"), &mut chosen, place, value).unwrap_err()
    };
    for (place, value) in [
        ("rules.pick.when.0.time.day", "someday"),
        ("rules.pick.when.0.time.at", "25:00"),
        ("rules.pick.when.0.time.at", "noon"),
        ("rules.pick.work.tonight.pick.count", "0"),
        ("rules.pick.work.tonight.pick.count", "many"),
        ("rules.pick.then.0.message.text", "Anything"),
        ("rules.other.when.0.time.at", "10:00"),
        ("choices.evening", "5"),
        ("choices.evening", ""),
        ("choices.other", "5"),
        ("name", "Other"),
        ("", ""),
    ] {
        assert_eq!(refused(place, value).at, place, "{place} = {value}");
    }
}

#[test]
fn a_choice_names_what_it_is_or_asks_again_when_it_is_gone() {
    let creation = made("sunday-pick");
    let mut chosen = Made::starts(&creation);
    chosen.insert("shelf".to_owned(), text("winter"));
    let turn = Made::turn(file("sunday-pick"), &chosen, "choices.shelf", Language::English).unwrap();
    assert_eq!((turn.now.as_str(), turn.optional), ("winter", true));
    assert_eq!(turn.turns, Turns::Own(ChoiceKind::Shelf));
    let lost = ["shelf".to_owned()];
    let english = Made::chosen_words(&creation, &chosen, &lost, Language::English);
    let spanish = Made::chosen_words(&creation, &chosen, &lost, Language::Spanish);
    assert_eq!(english["shelf"], "Which collection now?");
    assert_eq!(spanish["shelf"], "¿Which collection ahora?");
    assert_eq!(
        (english["evening"].as_str(), spanish["evening"].as_str()),
        ("3 hours", "3 horas")
    );
}

#[test]
fn lengths_and_days_are_said_the_way_people_say_them() {
    let lengths = [
        (40, "40 minutes", "40 minutos"),
        (3, "5 minutes", "5 minutos"),
        (62, "an hour", "una hora"),
        (88, "an hour and a half", "una hora y media"),
        (118, "2 hours", "2 horas"),
        (155, "2 and a half hours", "2 horas y media"),
    ];
    for (minutes, english, spanish) in lengths {
        for (language, words) in [(Language::English, english), (Language::Spanish, spanish)] {
            let mut library = MadeUp::evening();
            library.books.truncate(1);
            library.books[0]
                .values
                .insert("minutes".to_owned(), Value::Number(minutes));
            let creation = made("sunday-pick");
            let (chosen, kept) = (Made::starts(&creation), Kept::new());
            let mut asked = asked(&chosen, &kept, Because::Time);
            asked.language = language;
            let ran = Made::run(&creation, "pick", &asked, &library, None::<&crate::library::Stand>).unwrap();
            let said = ran.changes.iter().find_map(|change| match change {
                Change::Message { text, .. } => Some(text.as_str()),
                _ => None,
            });
            assert_eq!(said, Some(format!("Today: The Time Machine, about {words}.").as_str()));
        }
    }
    let days = [
        (0, "Today", "Hoy"),
        (1, "Yesterday", "Ayer"),
        (3, "Thursday", "El jueves"),
        (7, "20 December", "20 de diciembre"),
        (400, "22 November 2025", "22 de noviembre de 2025"),
    ];
    for (ago, english, spanish) in days {
        for (language, words) in [(Language::English, english), (Language::Spanish, spanish)] {
            let creation = made("sunday-pick");
            let chosen = Made::starts(&creation);
            let pick = row(
                &[
                    ("book", Value::Book("b1".to_owned())),
                    ("day", Value::Day(SUNDAY - ago)),
                ],
                &[],
            );
            let kept = Kept::from([("picks".to_owned(), vec![pick])]);
            let mut asked = asked(&chosen, &kept, Because::Looking);
            asked.language = language;
            let shown = Made::show(
                &creation,
                wordperch_creations_api::format::Place::Home,
                &asked,
                &MadeUp::evening(),
            )
            .unwrap();
            assert!(
                matches!(&shown[0], Shown::Book { note: Some(note), .. } if note == words),
                "{ago}: {shown:?}"
            );
        }
    }
}

#[test]
fn a_pick_says_how_many_fit_and_which_others() {
    let creation = made("sunday-pick");
    let (chosen, kept) = (Made::starts(&creation), Kept::new());
    let asked = asked(&chosen, &kept, pressed(None, &[]));
    let ran = Made::run(
        &creation,
        "pick",
        &asked,
        &MadeUp::evening(),
        None::<&crate::library::Stand>,
    )
    .unwrap();
    assert_eq!((ran.fits, ran.others.len()), (3, 2));
}

#[test]
fn what_stands_around_the_sentence_is_said_plainly() {
    use wordperch_creations_api::run::Around;
    let (pick, line, close) = (made("sunday-pick"), made("morning-line"), made("nearly-done"));
    let (asks, joins) = (made("suspects"), made("found-twice"));
    let (order, keeps) = (made("reading-order"), made("keep-finished"));
    let today = SUNDAY;
    let moment = |day, minute| Around::Moment { day, today, minute };
    let all = [
        (moment(SUNDAY, 960), "Today at 4 pm", "Hoy a las 16:00"),
        (moment(SUNDAY + 1, 450), "Tomorrow at 7:30 am", "Mañana a las 7:30"),
        (moment(SUNDAY + 6, 720), "Saturday at noon", "El sábado a las 12:00"),
        (moment(SUNDAY + 7, 960), "Sunday at 4 pm", "El domingo a las 16:00"),
        (
            moment(SUNDAY + 8, 60),
            "4 January 2027 at 1 am",
            "4 de enero de 2027 a la 1:00",
        ),
        (Around::Day { day: SUNDAY - 1, today }, "Yesterday", "Ayer"),
        (Around::Length(118), "About 2 hours", "Dura 2 horas"),
        (Around::OneOf(14), "one of 14 that fit", "uno de 14 que encajan"),
        (Around::First(&pick), "Your first Sunday", "Tu primer domingo"),
        (Around::First(&line), "Your first morning", "Tu primera mañana"),
        (Around::First(&close), "Right now", "Ahora mismo"),
        (Around::Before(&pick), "Sundays before", "Domingos anteriores"),
        (Around::Before(&line), "Before", "Antes"),
        (Around::Before(&order), "After that", "Después"),
        (Around::Before(&close), "Also", "También"),
        (Around::Before(&keeps), "Before", "Antes"),
        (
            Around::May(&keeps),
            "It can see your books and how far you are in them. It can put books in the collection you choose, and you can take that back. It doesn’t ask an AI.",
            "Puede ver tus libros y por dónde vas en ellos. Puede poner libros en la colección que elijas, y puedes deshacerlo. No pregunta a una IA.",
        ),
        (
            Around::Waits(&order),
            "When you finish a book",
            "Cuando terminas un libro",
        ),
        (Around::Waits(&line), "", ""),
        (Around::Found, "It would have found", "Habría encontrado"),
        (
            Around::May(&pick),
            "It can see your books and how far you are in them. It can’t change anything, and it doesn’t ask an AI.",
            "Puede ver tus libros y por dónde vas en ellos. No puede cambiar nada ni pregunta a una IA.",
        ),
        (
            Around::May(&line),
            "It can see your highlights and notes. It can’t change anything, and it doesn’t ask an AI.",
            "Puede ver tus resaltados y notas. No puede cambiar nada ni pregunta a una IA.",
        ),
        (
            Around::May(&asks),
            "It can see how far you are in your books and what you have read of a book. It can’t change anything.",
            "Puede ver por dónde vas en tus libros y lo que has leído de un libro. No puede cambiar nada.",
        ),
        (
            Around::May(&joins),
            "It can see your books. It doesn’t ask an AI.",
            "Puede ver tus libros. No pregunta a una IA.",
        ),
        (
            Around::Stopped,
            "It stopped: it didn’t work three times in a row.",
            "Se ha detenido: no ha funcionado tres veces seguidas.",
        ),
    ];
    for (around, english, spanish) in all {
        assert_eq!(Made::around(around, Language::English), english);
        assert_eq!(Made::around(around, Language::Spanish), spanish);
    }
}

#[test]
fn a_diary_says_what_it_adds_and_why_it_paused() {
    use wordperch_creations_api::run::Around;
    let diary = made("reading-diary");
    let added = Around::Added {
        helper: "Reading diary",
        book: "Emma",
    };
    let all = [
        (
            Around::May(&diary),
            "It can see your books, how far you are in them and your highlights. It adds to one page in your notes, its own. It never changes or removes anything you wrote.",
            "Puede ver tus libros, por dónde vas en ellos y tus resaltados. Añade a una sola página de tus notas, la suya. Nunca cambia ni borra nada que hayas escrito.",
        ),
        (
            Around::Unread,
            "WordPerch can’t show this one right now. It may need a newer version.",
            "WordPerch no puede mostrarlo ahora mismo. Puede que necesite una versión más reciente.",
        ),
        (Around::Dated(SUNDAY - 1), "26 December 2026", "26 de diciembre de 2026"),
        (added, "Reading diary added Emma", "Reading diary añadió Emma"),
        (
            Around::Unwritten,
            "Your last few books would look like this",
            "Así quedarían tus últimos libros",
        ),
        (
            Around::PageGone,
            "Its page isn’t in your notes any more, so it paused. Turn it on again and it starts a new page.",
            "Su página ya no está en tus notas, así que se ha pausado. Vuelve a activarlo y empezará una nueva.",
        ),
        (
            Around::PageFull,
            "There’s no room left on its page, so it paused. Turn it on again and it starts a new page.",
            "Su página está llena, así que se ha pausado. Vuelve a activarlo y empezará una nueva.",
        ),
    ];
    for (around, english, spanish) in all {
        assert_eq!(Made::around(around, Language::English), english);
        assert_eq!(Made::around(around, Language::Spanish), spanish);
    }
}
