use wordperch_creations_api::format::{Place, Source};

use super::calendar::{Civil, Roughly, civil, roughly, weekday};
use super::phrase::{Much, Phrase, Title, Tongue};

pub(super) struct Spanish;

const FEW: [&str; 12] = [
    "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce",
];

const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

impl Tongue for Spanish {
    fn phrase(&self, phrase: Phrase) -> &'static str {
        match phrase {
            Phrase::Timed => "{} {}.",
            Phrase::Happened => "{}, {}.",
            Phrase::Every => "cada {} a {}",
            Phrase::BookFinished => "cuando terminas un libro",
            Phrase::ChapterFinished => "cuando terminas un capítulo",
            Phrase::ChapterFinishedOf => "cuando terminas un capítulo de {}",
            Phrase::Highlighted => "cuando resaltas algo",
            Phrase::NoteWritten => "cuando escribes una nota",
            Phrase::QuizFinished => "cuando terminas un cuestionario",
            Phrase::BookAdded => "cuando se añade un libro",
            Phrase::WordLookedUp => "cuando buscas una palabra",
            Phrase::Tapped => "cuando tocas {}",
            Phrase::BySameAuthorAs => " del mismo autor que {}",
            Phrase::WithSameAs => " con el mismo {} que {}",
            Phrase::OneOfBooks => "uno",
            Phrase::FromShelf => " de {}",
            Phrase::And => " y ",
            Phrase::CommaAnd => ", y ",
            Phrase::Named => "«{}»",
            Phrase::Picks => "elige {}",
            Phrase::Never => ", sin repetir",
            Phrase::LeavesOut => "deja fuera lo que ya está en {}",
            Phrase::KeepsThoseIn => "se queda con los que tienen el mismo {} que {}",
            Phrase::PutsTogether => "junta los que son iguales",
            Phrase::AsksAboutIt => "le pregunta a tu IA sobre él: «{}»",
            Phrase::AsksAboutSoFar => "le pregunta a tu IA sobre lo que llevas leído: «{}»",
            Phrase::AsksAbout => "le pregunta a tu IA: «{}»",
            Phrase::ReadsIt => "lee ese capítulo",
            Phrase::ReadsSoFar => "lee lo que llevas leído",
            Phrase::LooksThrough => "mira {}",
            Phrase::LooksAtIt => "mira ese libro",
            Phrase::AddsIt => "va a {}",
            Phrase::Writes => "va a tu diario de lectura con {}",
            Phrase::AddsThem => "lo guarda todo en {}",
            Phrase::AddsAnswers => "añade las respuestas a {}",
            Phrase::AsksYou => "te pide {}",
            Phrase::Updates => "actualiza {}",
            Phrase::ComesBackIn => "vuelve dentro de {}",
            Phrase::ComesBackLater => "tarda más en volver",
            Phrase::Messages => "te envía un mensaje",
            Phrase::Joins => "reúne en ese {}",
            Phrase::Sends => "envía lo que escribiste a {}",
            Phrase::YouSee => "{} ves {}.",
            Phrase::YouCanTap => "{} puedes tocar {}.",
            Phrase::Latest => "lo último",
            Phrase::LatestFew => "los últimos {}",
            Phrase::Picked => "lo que ha elegido",
            Phrase::UpToFrom => "hasta {0} de {2}{1}",
            Phrase::InThisBook => "{} del libro, hasta donde has leído",
            Phrase::SideBySide => "{}, uno al lado del otro",
            Phrase::YourBooks => "tus libros",
            Phrase::BooksOn => "los libros de {}",
            Phrase::NotStarted => " que no has empezado",
            Phrase::Reading => " que estás leyendo",
            Phrase::Finished => " que has terminado",
            Phrase::NotFinished => " que no has terminado",
            Phrase::Due => " que ya tocan",
            Phrase::FinishedLast => " que has terminado en {}",
            Phrase::FinishedBefore => " que terminaste hace más de {}",
            Phrase::AddedLast => " añadidos en {}",
            Phrase::AddedBefore => " añadidos hace más de {}",
            Phrase::Long => " de {} como mucho",
            Phrase::PercentRead => " con al menos el {} % leído",
            Phrase::WithSame => " con el mismo {}",
            Phrase::Is => " con {} «{}»",
            Phrase::IsNot => " sin {} «{}»",
            Phrase::AtLeast => " con {} {} o más",
            Phrase::AtMost => " con {} {} como mucho",
            Phrase::Today => "hoy",
            Phrase::Which => "¿{}?",
            Phrase::WhichNow => "¿{} ahora?",
            Phrase::AsksOnce => "Le pregunta a tu IA una vez cada vez.",
            Phrase::AsksTwice => "Le pregunta a tu IA dos veces cada vez: una para buscar y otra para comprobar.",
        }
    }

    fn title(&self, title: Title) -> &'static str {
        match title {
            Title::EachDay => "Cada día",
            Title::Day => "Qué día",
            Title::Clock => "A qué hora",
            Title::Count => "Cuántos elige",
            Title::Most => "Cuántos ves",
            Title::Length => "Cuánto puede durar",
            Title::Percent => "Cuánto llevas leído",
            Title::Days => "Hace cuánto",
        }
    }

    fn place(&self, place: Place) -> &'static str {
        match place {
            Place::Home => "en Inicio",
            Place::Page => "en su página",
            Place::BookPage => "en la página de un libro",
            Place::ChapterEnd => "al final de un capítulo",
            Place::TvPause => "en el televisor al pausar",
        }
    }

    fn things(&self, source: &Source, much: Much) -> &'static str {
        match (source, much) {
            (Source::Books, Much::All) => "los libros",
            (Source::Books, Much::Your) => "tus libros",
            (Source::Books, Much::UpTo) => "hasta {} libros",
            (Source::Books, Much::Of) => "{} de tus libros",
            (Source::Highlights, Much::All | Much::Your) => "tus resaltados",
            (Source::Highlights, Much::UpTo) => "hasta {} resaltados",
            (Source::Highlights, Much::Of) => "{} de tus resaltados",
            (Source::Notes, Much::All | Much::Your) => "tus notas",
            (Source::Notes, Much::UpTo) => "hasta {} notas",
            (Source::Notes, Much::Of) => "{} de tus notas",
            (Source::Words, Much::All | Much::Your) => "las palabras que has buscado",
            (Source::Words, Much::UpTo) => "hasta {} palabras que has buscado",
            (Source::Words, Much::Of) => "{} de las palabras que has buscado",
            (Source::Chapters, Much::All | Much::Your) => "los capítulos que has leído",
            (Source::Chapters, Much::UpTo) => "hasta {} capítulos que has leído",
            (Source::Chapters, Much::Of) => "{} de los capítulos que has leído",
            (Source::People, Much::All | Much::Your) => "las personas",
            (Source::People, Much::UpTo) => "hasta {} personas",
            (Source::People, Much::Of) => "{} de las personas",
            (Source::Places, Much::All | Much::Your) => "los lugares",
            (Source::Places, Much::UpTo) => "hasta {} lugares",
            (Source::Places, Much::Of) => "{} de los lugares",
            (Source::Passages | Source::List(_), Much::All | Much::Your) => "lo que has leído",
            (Source::Passages | Source::List(_), Much::UpTo) => "hasta {} pasajes",
            (Source::Passages | Source::List(_), Much::Of) => "{} de los pasajes que has leído",
        }
    }

    fn few(&self, count: i64, source: Option<&Source>) -> String {
        let feminine = matches!(source, Some(Source::Notes | Source::Words | Source::People));
        if count == 1 && feminine {
            return "una".to_owned();
        }
        let word = usize::try_from(count - 1).ok().and_then(|index| FEW.get(index));
        word.map_or_else(|| count.to_string(), |word| (*word).to_owned())
    }

    fn next(&self, count: i64) -> String {
        if count == 1 {
            "el siguiente".to_owned()
        } else {
            format!("los {} siguientes", self.few(count, None))
        }
    }

    fn lines(&self, count: i64) -> &'static str {
        match count {
            ..=0 => "ninguna frase",
            1 => "la última frase que resaltaste",
            _ => "las tres últimas frases que resaltaste",
        }
    }

    fn minutes(&self, minutes: i64) -> String {
        match (minutes / 60, minutes % 60) {
            (0, minutes) => format!("{minutes} minutos"),
            (1, 0) => "una hora".to_owned(),
            (hours, 0) => format!("{hours} horas"),
            (hours, minutes) => format!("{hours} h {minutes} min"),
        }
    }

    fn days(&self, days: u64, last: bool) -> String {
        match (days, last) {
            (1, true) => "el último día".to_owned(),
            (1, false) => "un día".to_owned(),
            (7, true) => "la última semana".to_owned(),
            (7, false) => "una semana".to_owned(),
            (30, true) => "el último mes".to_owned(),
            (30, false) => "un mes".to_owned(),
            (90, true) => "los últimos tres meses".to_owned(),
            (90, false) => "tres meses".to_owned(),
            (180, true) => "los últimos seis meses".to_owned(),
            (180, false) => "seis meses".to_owned(),
            (365, true) => "el último año".to_owned(),
            (365, false) => "un año".to_owned(),
            (days, true) => format!("los últimos {days} días"),
            (days, false) => format!("{days} días"),
        }
    }

    fn weekday(&self, day: &str) -> String {
        let day = match day {
            "monday" => "lunes",
            "tuesday" => "martes",
            "wednesday" => "miércoles",
            "thursday" => "jueves",
            "friday" => "viernes",
            "saturday" => "sábado",
            _ => "domingo",
        };
        day.to_owned()
    }

    fn clock(&self, hour: u8, minute: u8) -> String {
        let article = if hour == 1 { "la" } else { "las" };
        format!("{article} {hour}:{minute:02}")
    }

    fn field(&self, field: &str) -> String {
        let known = match field.trim_end_matches("-key") {
            "title" => "título",
            "author" => "autor",
            "format" => "formato",
            "chapter" => "capítulo",
            "series" => "serie",
            "language" => "idioma",
            "pages" => "páginas",
            "words" => "palabras",
            "times" => "veces",
            other => return other.replace('-', " "),
        };
        known.to_owned()
    }

    fn every_day(&self) -> &'static str {
        "día"
    }

    fn roughly(&self, minutes: i64) -> String {
        match roughly(minutes) {
            Roughly::Minutes(minutes) => format!("{minutes} minutos"),
            Roughly::Hours { hours: 1, half: false } => "una hora".to_owned(),
            Roughly::Hours { hours: 1, half: true } => "una hora y media".to_owned(),
            Roughly::Hours { hours, half: false } => format!("{hours} horas"),
            Roughly::Hours { hours, half: true } => format!("{hours} horas y media"),
        }
    }

    fn date(&self, day: i64, today: i64) -> String {
        match today - day {
            -1 => return "Mañana".to_owned(),
            0 => return "Hoy".to_owned(),
            1 => return "Ayer".to_owned(),
            -7..=-2 | 2..=6 => return format!("El {}", self.weekday(weekday(day))),
            _ => {}
        }
        let Civil { year, month, date } = civil(day);
        let month = MONTHS.get(month).copied().unwrap_or_default();
        if year == civil(today).year {
            format!("{date} de {month}")
        } else {
            self.dated(day)
        }
    }

    fn dated(&self, day: i64) -> String {
        let Civil { year, month, date } = civil(day);
        let month = MONTHS.get(month).copied().unwrap_or_default();
        format!("{date} de {month} de {year}")
    }

    fn yes_no(&self, yes: bool) -> &'static str {
        if yes { "sí" } else { "no" }
    }
}
