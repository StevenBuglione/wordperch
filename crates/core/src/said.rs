use crate::language::Language;

pub const HOLE: &str = "{}";

pub type Pair = (&'static str, &'static str);

fn values<'a>(template: &str, kept: &'a str) -> Option<Vec<&'a str>> {
    let mut parts = template.split(HOLE);
    let mut rest = kept.strip_prefix(parts.next()?)?;
    let mut found = Vec::new();
    let mut parts = parts.peekable();
    while let Some(part) = parts.next() {
        let end = if parts.peek().is_none() {
            rest.len().checked_sub(part.len()).filter(|_| rest.ends_with(part))?
        } else {
            rest.find(part)?
        };
        found.push(&rest[..end]);
        rest = &rest[end + part.len()..];
    }
    rest.is_empty().then_some(found)
}

fn filled(template: &str, values: &[&str]) -> String {
    let mut said = String::new();
    let mut values = values.iter();
    for (at, part) in template.split(HOLE).enumerate() {
        if at > 0 {
            said.push_str(values.next().unwrap_or(&""));
        }
        said.push_str(part);
    }
    said
}

pub fn again(table: &[Pair], kept: &str, language: Language) -> Option<String> {
    if language == Language::English {
        return None;
    }
    let whole = table.iter().find(|(english, _)| *english == kept);
    whole.map(|(_, spanish)| (*spanish).to_owned()).or_else(|| {
        table
            .iter()
            .filter(|(english, _)| english.contains(HOLE))
            .find_map(|(english, spanish)| Some(filled(spanish, &values(english, kept)?)))
    })
}

pub fn uneven(table: &[Pair]) -> Vec<&'static str> {
    let holes = |text: &str| text.matches(HOLE).count();
    table
        .iter()
        .filter(|(english, spanish)| holes(english) != holes(spanish))
        .map(|(english, _)| *english)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &[Pair] = &[("Ready.", "Listo."), ("{} needs {}.", "{} necesita {}.")];

    #[test]
    fn a_known_sentence_is_said_again_with_its_values() {
        assert_eq!(again(TABLE, "Ready.", Language::Spanish).as_deref(), Some("Listo."));
        assert_eq!(
            again(TABLE, "Stump needs 1.2.", Language::Spanish).as_deref(),
            Some("Stump necesita 1.2.")
        );
    }

    #[test]
    fn english_and_unknown_sentences_are_left_alone() {
        assert_eq!(again(TABLE, "Ready.", Language::English), None);
        assert_eq!(again(TABLE, "Something else", Language::Spanish), None);
    }

    #[test]
    fn a_translation_without_a_value_is_found() {
        assert_eq!(uneven(TABLE), Vec::<&str>::new());
        assert_eq!(uneven(&[("{} is off", "Apagado")]), ["{} is off"]);
    }
}
