use std::collections::HashMap;

use wordperch_core::utf16;
use wordperch_intelligence_api::voice::session::Ahead;

use super::words::{owner, words};

const LEAST_WORDS: usize = 400;
const NOUNS_IN: usize = 8;

#[derive(Debug, Default)]
struct Seen {
    small: usize,
    within: usize,
    capital: usize,
}

fn unread(text: &str, offset: i32) -> String {
    let from = usize::try_from(offset).unwrap_or_default();
    utf16::from_units(&text.encode_utf16().skip(from).collect::<Vec<_>>())
}

fn share_of_capitals(sections: &[(String, String)]) -> bool {
    let (mut all, mut capitals) = (0_usize, 0_usize);
    for word in sections.iter().flat_map(|(_, text)| words(text)) {
        if !word.opens && !word.shouted() {
            all += 1;
            capitals += usize::from(word.capital());
        }
    }
    all >= LEAST_WORDS && capitals * NOUNS_IN >= all
}

pub(in crate::voice) fn ahead(sections: &[(String, String)], place: Option<(&str, i32)>) -> Ahead {
    let place = place.and_then(|(href, offset)| {
        let at = sections.iter().position(|(section, _)| section == href)?;
        Some((at, offset))
    });
    let mut seen: HashMap<String, Seen> = HashMap::new();
    for (at, (_, text)) in sections.iter().enumerate() {
        let left = match place {
            Some((reached, _)) if at < reached => continue,
            Some((reached, offset)) if at == reached => unread(text, offset),
            Some(_) | None => text.clone(),
        };
        for word in words(&left) {
            let one = seen.entry(owner(&word.plain).to_owned()).or_default();
            if word.capital() {
                one.capital += 1;
                one.within += usize::from(!word.opens && !word.shouted());
            } else {
                one.small += 1;
            }
        }
    }
    let named = |one: &Seen| one.capital > 0 && one.small == 0 || one.within > one.small;
    Ahead {
        names: seen
            .into_iter()
            .filter(|(_, one)| named(one))
            .map(|(word, _)| word)
            .collect(),
        capital_nouns: share_of_capitals(sections),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(texts: &[&str]) -> Vec<(String, String)> {
        let sections = (1..).zip(texts);
        sections
            .map(|(at, text)| (format!("c{at}"), (*text).to_owned()))
            .collect()
    }

    #[test]
    fn only_names_past_the_readers_place_are_ahead() {
        let sections = book(&[
            "Mara waited. Corin came.",
            "¿Cuántas? preguntó. No sé cuántas. Then Thornmouth fell, and Will ran.",
        ]);
        let ahead = ahead(&sections, Some(("c1", 13)));
        for name in ["corin", "thornmouth", "will"] {
            assert!(ahead.names.contains(name), "{name}");
        }
        for word in ["mara", "cuántas", "fell"] {
            assert!(!ahead.names.contains(word), "{word}");
        }
        assert!(super::ahead(&sections, Some(("c2", i32::MAX))).names.is_empty());
        assert!(
            super::ahead(&sections, None).names.contains("mara"),
            "nothing is read yet"
        );
    }

    #[test]
    fn a_heading_in_capitals_makes_no_names() {
        let sections = book(&["THE NINTH STAIR\nShe climbed the ninth stair."]);
        assert!(ahead(&sections, None).names.iter().all(|word| word == "she"));
    }

    #[test]
    fn a_book_shows_whether_its_language_capitalises_every_noun() {
        let german = "Er nahm die Lampe vom Tisch und ging in die Nacht. ".repeat(60);
        let english = "He took the lamp from the table and went with Mara into the night. ".repeat(60);
        assert!(ahead(&book(&[&german]), None).capital_nouns);
        assert!(!ahead(&book(&[&english]), None).capital_nouns);
        let short = ahead(&book(&["Er nahm die Lampe."]), None);
        assert!(!short.capital_nouns, "too little to tell");
    }
}
