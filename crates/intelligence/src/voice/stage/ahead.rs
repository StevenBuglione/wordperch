use wordperch_core::utf16;
use wordperch_intelligence_api::voice::session::Ahead;

fn split(text: &str, offset: i32) -> (String, String) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let at = usize::try_from(offset).unwrap_or_default().min(units.len());
    let (read, left) = units.split_at(at);
    (utf16::from_units(read), utf16::from_units(left))
}

fn texts(sections: &[(String, String)]) -> Vec<&str> {
    sections.iter().map(|(_, text)| text.as_str()).collect()
}

pub(in crate::voice) fn ahead(sections: &[(String, String)], place: Option<(&str, i32)>) -> Ahead {
    let at = place.and_then(|(href, _)| sections.iter().position(|(section, _)| section == href));
    let (before, rest) = sections.split_at(at.unwrap_or(0));
    let (Some(_), Some((_, offset)), Some(((_, here), after))) = (at, place, rest.split_first()) else {
        return Ahead::new(&[], &texts(sections));
    };
    let (read, left) = split(here, offset);
    let read: Vec<&str> = texts(before).into_iter().chain([read.as_str()]).collect();
    let left: Vec<&str> = [left.as_str()].into_iter().chain(texts(after)).collect();
    Ahead::new(&read, &left)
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
