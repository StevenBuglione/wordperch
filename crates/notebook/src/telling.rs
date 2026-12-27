use wordperch_core::language::Language;

const ANSWERS: &str = "What you read answers your question: \u{201c}";

const DEEDS: [(&str, &str); 8] = [
    ("made a page", "creó una página"),
    ("made # pages", "creó # páginas"),
    ("added to a page", "amplió una página"),
    ("added to # pages", "amplió # páginas"),
    ("answered a question", "respondió a una pregunta"),
    ("answered # questions", "respondió a # preguntas"),
    ("brought the story up to date", "puso al día la historia"),
    ("tidied your notes", "ordenó tus notas"),
];

pub(crate) fn told(kept: String, language: Language) -> String {
    match language {
        Language::English => kept,
        Language::Spanish => spanish(&kept).unwrap_or(kept),
    }
}

fn spanish(kept: &str) -> Option<String> {
    if let Some(question) = between(kept, ANSWERS, "\u{201d}") {
        return Some(format!("Lo que has leído responde a tu pregunta: «{question}»"));
    }
    if let Some(book) = between(kept, "WordPerch put ", " on one page.") {
        return Some(format!("WordPerch reunió {book} en una sola página."));
    }
    if let Some(book) = between(kept, "WordPerch brought your page about ", " up to date.") {
        return Some(format!("WordPerch puso al día tu página sobre {book}."));
    }
    let deeds = between(kept, "WordPerch ", ".")?;
    let (before, last) = deeds.rsplit_once(" and ").unwrap_or(("", deeds));
    let before = before.split(", ").filter(|deed| !deed.is_empty());
    let before = before.map(deed).collect::<Option<Vec<_>>>()?.join(", ");
    let last = deed(last)?;
    Some(if before.is_empty() {
        format!("WordPerch {last}.")
    } else {
        format!("WordPerch {before} y {last}.")
    })
}

fn between<'a>(kept: &'a str, start: &str, end: &str) -> Option<&'a str> {
    kept.strip_prefix(start)?.strip_suffix(end)
}

fn deed(english: &str) -> Option<String> {
    let number: String = english.chars().filter(char::is_ascii_digit).collect();
    let pattern = if number.is_empty() {
        english.to_owned()
    } else {
        english.replacen(&number, "#", 1)
    };
    DEEDS
        .iter()
        .find(|(known, _)| *known == pattern)
        .map(|(_, said)| said.replace('#', &number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_done_to_the_notes_is_told_in_spanish() {
        for (kept, said) in [
            (
                "WordPerch made 2 pages, added to a page and brought the story up to date.",
                "WordPerch creó 2 páginas, amplió una página y puso al día la historia.",
            ),
            ("WordPerch tidied your notes.", "WordPerch ordenó tus notas."),
            (
                "WordPerch put Pride and Prejudice on one page.",
                "WordPerch reunió Pride and Prejudice en una sola página.",
            ),
            (
                "WordPerch brought your page about Emma up to date.",
                "WordPerch puso al día tu página sobre Emma.",
            ),
            (
                "What you read answers your question: \u{201c}Who rang?\u{201d}",
                "Lo que has leído responde a tu pregunta: «Who rang?»",
            ),
            ("WordPerch sang and danced.", "WordPerch sang and danced."),
        ] {
            assert_eq!(told(kept.to_owned(), Language::Spanish), said);
            assert_eq!(told(kept.to_owned(), Language::English), kept);
        }
    }
}
