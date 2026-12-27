use wordperch_creations_api::Need;
use wordperch_creations_api::format::{Creation, Every, Piece, Point, Source, When};
use wordperch_creations_api::run::{Around, Language};

use super::phrase::Tongue;
use super::{happening, tongue};
use crate::needs::{needs, only_lines};

enum Rhythm {
    Week(String),
    Day(u8),
    Never,
}

fn rhythm(creation: &Creation) -> Rhythm {
    let times = creation.rules.iter().flat_map(|rule| &rule.when);
    let first = times.into_iter().find_map(|when| match when {
        When::Time { every, day, at } => Some((every, day, at)),
        When::Event { .. } | When::Press { .. } => None,
    });
    match first {
        Some((Every::Week, Some(Point::Words(pieces)), _)) => match pieces.first() {
            Some(Piece::Said(day)) => Rhythm::Week(day.clone()),
            Some(Piece::Slot(_)) | None => Rhythm::Never,
        },
        None | Some((Every::Week, _, _)) => Rhythm::Never,
        Some((Every::Day, _, at)) => {
            let hour = at.split_once(':').and_then(|(hour, _)| hour.parse().ok());
            Rhythm::Day(hour.unwrap_or(0))
        }
    }
}

const fn part(hour: u8, language: Language) -> &'static str {
    match (hour, language) {
        (0..12, Language::English) => "Your first morning",
        (12..18, Language::English) => "Your first afternoon",
        (_, Language::English) => "Your first evening",
        (0..12, Language::Spanish) => "Tu primera mañana",
        (12..20, Language::Spanish) => "Tu primera tarde",
        (_, Language::Spanish) => "Tu primera noche",
    }
}

fn first(creation: &Creation, tongue: &dyn Tongue, language: Language) -> String {
    match (rhythm(creation), language) {
        (Rhythm::Week(day), Language::English) => format!("Your first {}", tongue.weekday(&day)),
        (Rhythm::Week(day), Language::Spanish) => format!("Tu primer {}", tongue.weekday(&day)),
        (Rhythm::Day(hour), _) => part(hour, language).to_owned(),
        (Rhythm::Never, Language::English) => "Right now".to_owned(),
        (Rhythm::Never, Language::Spanish) => "Ahora mismo".to_owned(),
    }
}

fn waits(creation: &Creation, tongue: &dyn Tongue) -> String {
    let mut whens = creation.rules.iter().flat_map(|rule| &rule.when);
    let kind = whens.find_map(|when| match when {
        When::Event { kind, .. } => Some(kind),
        When::Time { .. } | When::Press { .. } => None,
    });
    let words = kind.map_or("", |kind| tongue.phrase(happening(kind)));
    let mut letters = words.chars();
    let first: String = letters.next().map_or_default(|first| first.to_uppercase().collect());
    format!("{first}{}", letters.as_str())
}

fn beside(creation: &Creation, language: Language) -> Option<&'static str> {
    let mut looks = creation.shows.iter().flat_map(|show| &show.look);
    if looks.any(|look| !matches!(look.from, Source::Books)) {
        return None;
    }
    let mut sorts = creation.shows.iter().flat_map(|show| &show.look);
    let placed = sorts.find_map(|look| look.sort.as_ref().filter(|sort| sort.by == "shelf-place"));
    Some(match (placed.map(|sort| sort.down), language) {
        (Some(true), _) => return None,
        (Some(false), Language::English) => "After that",
        (Some(false), Language::Spanish) => "Después",
        (None, Language::English) => "Also",
        (None, Language::Spanish) => "También",
    })
}

fn before(creation: &Creation, tongue: &dyn Tongue, language: Language) -> String {
    if let Some(words) = beside(creation, language) {
        return words.to_owned();
    }
    match (rhythm(creation), language) {
        (Rhythm::Week(day), Language::English) => format!("{}s before", tongue.weekday(&day)),
        (Rhythm::Week(day), Language::Spanish) => {
            let day = tongue.weekday(&day);
            let plural = if day.ends_with('s') { "" } else { "s" };
            let mut letters = day.chars();
            let first: String = letters.next().map_or_default(|first| first.to_uppercase().collect());
            format!("{first}{}{plural} anteriores", letters.as_str())
        }
        (Rhythm::Day(_) | Rhythm::Never, Language::English) => "Before".to_owned(),
        (Rhythm::Day(_) | Rhythm::Never, Language::Spanish) => "Antes".to_owned(),
    }
}

const fn sees(need: Need, books: bool, lines: bool, language: Language) -> Option<&'static str> {
    Some(match (need, language) {
        (Need::Books, Language::English) => "your books",
        (Need::Books, Language::Spanish) => "tus libros",
        (Need::Reading, Language::English) if !books => "how far you are in your books",
        (Need::Reading, Language::Spanish) if !books => "por dónde vas en tus libros",
        (Need::Reading, Language::English) => "how far you are in them",
        (Need::Reading, Language::Spanish) => "por dónde vas en ellos",
        (Need::Notes, Language::English) if lines => "your highlights",
        (Need::Notes, Language::Spanish) if lines => "tus resaltados",
        (Need::Notes, Language::English) => "your highlights and notes",
        (Need::Notes, Language::Spanish) => "tus resaltados y notas",
        (Need::Passages, Language::English) => "what you have read of a book",
        (Need::Passages, Language::Spanish) => "lo que has leído de un libro",
        _ => return None,
    })
}

fn may(creation: &Creation, language: Language) -> String {
    let needs = needs(creation);
    let books = needs.contains(&Need::Books);
    let lines = only_lines(creation);
    let sees = |need: &Need| sees(*need, books, lines, language);
    let all: Vec<&str> = needs.iter().filter_map(sees).collect();
    let shelves = needs.contains(&Need::Shelve);
    let puts = match language {
        _ if !shelves => "",
        Language::English => "It can put books in the collection you choose, and you can take that back. ",
        Language::Spanish => "Puede poner libros en la colección que elijas, y puedes deshacerlo. ",
    };
    let writes = needs.contains(&Need::Write);
    let adds = match language {
        _ if !writes => "",
        Language::English => {
            "It adds to one page in your notes, its own. It never changes or removes anything you wrote. "
        }
        Language::Spanish => {
            "Añade a una sola página de tus notas, la suya. Nunca cambia ni borra nada que hayas escrito. "
        }
    };
    let changes = shelves || writes || needs.contains(&Need::ChangeBooks);
    let never = match (changes, needs.contains(&Need::Ask), language) {
        (true, false, _) if writes => "",
        (false, false, Language::English) => "It can’t change anything, and it doesn’t ask an AI.",
        (false, false, Language::Spanish) => "No puede cambiar nada ni pregunta a una IA.",
        (false, true, Language::English) => "It can’t change anything.",
        (false, true, Language::Spanish) => "No puede cambiar nada.",
        (true, false, Language::English) => "It doesn’t ask an AI.",
        (true, false, Language::Spanish) => "No pregunta a una IA.",
        (true, true, _) => "",
    };
    let (and, can) = match language {
        Language::English => (" and ", "It can see"),
        Language::Spanish => (" y ", "Puede ver"),
    };
    let list = match all.as_slice() {
        [] => String::new(),
        [one] => format!("{can} {one}. "),
        [rest @ .., last] => format!("{can} {}{and}{last}. ", rest.join(", ")),
    };
    format!("{list}{puts}{adds}{never}").trim_end().to_owned()
}

pub(crate) fn around(around: Around<'_>, language: Language) -> String {
    let tongue = tongue(language);
    match (around, language) {
        (Around::Day { day, today }, _) => tongue.date(day, today),
        (Around::Moment { day, today, minute }, _) => {
            let hour = u8::try_from(minute / 60).unwrap_or(0);
            let clock = tongue.clock(hour, u8::try_from(minute % 60).unwrap_or(0));
            let day = tongue.date(day, today);
            match language {
                Language::English => format!("{day} at {clock}"),
                Language::Spanish => format!("{day} a {clock}"),
            }
        }
        (Around::Length(minutes), Language::English) => format!("About {}", tongue.roughly(minutes)),
        (Around::Length(minutes), Language::Spanish) => format!("Dura {}", tongue.roughly(minutes)),
        (Around::OneOf(count), Language::English) => format!("one of {count} that fit"),
        (Around::OneOf(count), Language::Spanish) => format!("uno de {count} que encajan"),
        (Around::First(creation), _) => first(creation, tongue, language),
        (Around::Before(creation), _) => before(creation, tongue, language),
        (Around::May(creation), _) => may(creation, language),
        (Around::Waits(creation), _) => waits(creation, tongue),
        (Around::Found, Language::English) => "It would have found".to_owned(),
        (Around::Found, Language::Spanish) => "Habría encontrado".to_owned(),
        (Around::Stopped, Language::English) => "It stopped: it didn’t work three times in a row.".to_owned(),
        (Around::Stopped, Language::Spanish) => "Se ha detenido: no ha funcionado tres veces seguidas.".to_owned(),
        (Around::Unread, Language::English) => {
            "WordPerch can’t show this one right now. It may need a newer version.".to_owned()
        }
        (Around::Unread, Language::Spanish) => {
            "WordPerch no puede mostrarlo ahora mismo. Puede que necesite una versión más reciente.".to_owned()
        }
        (Around::Dated(day), _) => tongue.dated(day),
        (Around::Added { helper, book }, Language::English) => format!("{helper} added {book}"),
        (Around::Added { helper, book }, Language::Spanish) => format!("{helper} añadió {book}"),
        (Around::PageGone, Language::English) => {
            "Its page isn’t in your notes any more, so it paused. Turn it on again and it starts a new page.".to_owned()
        }
        (Around::PageGone, Language::Spanish) => {
            "Su página ya no está en tus notas, así que se ha pausado. Vuelve a activarlo y empezará una nueva."
                .to_owned()
        }
        (Around::PageFull, Language::English) => {
            "There’s no room left on its page, so it paused. Turn it on again and it starts a new page.".to_owned()
        }
        (Around::PageFull, Language::Spanish) => {
            "Su página está llena, así que se ha pausado. Vuelve a activarlo y empezará una nueva.".to_owned()
        }
        (Around::Unwritten, Language::English) => "Your last few books would look like this".to_owned(),
        (Around::Unwritten, Language::Spanish) => "Así quedarían tus últimos libros".to_owned(),
    }
}
