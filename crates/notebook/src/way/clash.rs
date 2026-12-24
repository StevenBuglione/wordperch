use std::collections::HashSet;

const NEVER: &str = "never no not dont without skip avoid omit drop leave stop \
    nunca no sin evita omite quita jamais pas sans évite nie nicht kein keine ohne mai non senza nunca não sem";
const BOUND: &str = "more than over above longer más de plus que mehr als più di mais";
const SHORT: &str = "short shorter brief briefer concise terse few fewer one-line one-sentence \
    corto cortos corta cortas breve breves court courte courts courtes bref kurz kurze kürzer brevi curto curtas";
const LONG: &str = "long longer detail details detailed full fuller thorough \
    largo largos larga largas detalle detalles detallado long longue longues détail détails \
    lang lange länger ausführlich lungo lunghe dettagli longo longas";
const LANGUAGES: [(&str, &str); 7] = [
    ("english", "english inglés anglais englisch inglese inglês"),
    (
        "spanish",
        "spanish español castellano espagnol spanisch spagnolo espanhol",
    ),
    ("french", "french francés français französisch francese francês"),
    ("german", "german alemán allemand deutsch tedesco alemão"),
    ("italian", "italian italiano italien italienisch"),
    (
        "portuguese",
        "portuguese portugués português portugais portugiesisch portoghese",
    ),
    (
        "dutch",
        "dutch holandés néerlandais niederländisch olandese holandês nederlands",
    ),
];
const ALONE: &str = "short brief one single line sentence word note notes page pages book books keep kept write written \
    make always never every each when what that this with from into them they their there about only just \
    please want like more than ones thing things down over also very \
    nota notas página páginas libro libros siempre cada cuando sobre solo escribe guarda \
    always include add put give show use";

fn listed(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|known| known == word)
}

fn words(text: &str) -> Vec<String> {
    let plain = text.to_lowercase().replace(['\u{2019}', '\''], "");
    plain
        .replace("one line", "one-line")
        .replace("one sentence", "one-sentence")
        .replace("una línea", "one-line")
        .replace("una frase", "one-sentence")
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

struct Said {
    refuses: bool,
    length: Option<bool>,
    language: Option<&'static str>,
    about: HashSet<String>,
}

impl Said {
    fn of(text: &str) -> Self {
        let words = words(text);
        let only_a_limit = |at: usize| words.iter().skip(at + 1).take(2).any(|word| listed(BOUND, word));
        let refuses = words
            .iter()
            .enumerate()
            .any(|(at, word)| listed(NEVER, word) && !only_a_limit(at));
        let has = |list: &str| words.iter().any(|word| listed(list, word));
        let length = match (has(SHORT), has(LONG)) {
            (true, false) => Some(!refuses),
            (false, true) => Some(refuses),
            _ => None,
        };
        let language = LANGUAGES.iter().find(|(_, names)| has(names)).map(|(name, _)| *name);
        let topic = |word: &&String| {
            word.chars().count() > 3 && ![ALONE, NEVER, BOUND, SHORT, LONG].iter().any(|list| listed(list, word))
        };
        let about = words
            .iter()
            .filter(topic)
            .map(|word| word.trim_end_matches('s').to_owned())
            .collect();
        Self {
            refuses,
            length,
            language,
            about,
        }
    }
}

pub(super) fn opposed(one: &str, other: &str) -> bool {
    let (one, other) = (Said::of(one), Said::of(other));
    let differ = |a: Option<bool>, b: Option<bool>| a.zip(b).is_some_and(|(a, b)| a != b);
    let tongues = one.language.zip(other.language).is_some_and(|(a, b)| a != b);
    let same_thing = one.about.intersection(&other.about).count() > 0;
    differ(one.length, other.length) || tongues || one.refuses != other.refuses && same_thing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_rules_that_say_opposite_things_are_noticed() {
        for (one, other) in [
            ("Keep every note to one line", "Write long notes with all the detail"),
            ("Keep notes short", "Don't keep notes short"),
            ("Always include the quote", "Never keep quotes"),
            ("Write my notes in Spanish", "Write my notes in English"),
            ("Skip what the characters wear", "Always say what characters wear"),
            ("Incluye siempre las citas", "Nunca pongas citas"),
        ] {
            assert!(opposed(one, other), "{one} / {other}");
            assert!(opposed(other, one), "{other} / {one}");
        }
    }

    #[test]
    fn rules_that_fit_together_are_left_alone() {
        for (one, other) in [
            ("Keep notes short", "Always include the quote"),
            ("Keep notes short", "Never write more than two sentences"),
            ("Never write more than two quotes", "Always include quotes"),
            ("Never keep quotes", "Don't write quotes from the introduction"),
            ("Write my notes in Spanish", "Keep quotes as they are"),
            ("Ask me about it a week later", "Never use the word interesting"),
        ] {
            assert!(!opposed(one, other), "{one} / {other}");
        }
    }
}
