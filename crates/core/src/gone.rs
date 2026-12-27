use crate::language::Language;

pub fn book(language: Language) -> &'static str {
    language.pick(
        "A book no longer on the server",
        "Un libro que ya no está en el servidor",
    )
}

pub fn said(title: String, language: Language) -> String {
    if title == book(Language::English) {
        book(language).to_owned()
    } else {
        title
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_words_for_a_missing_book_are_said_again() {
        let missing = book(Language::English).to_owned();
        assert_eq!(
            said(missing.clone(), Language::Spanish),
            "Un libro que ya no está en el servidor"
        );
        assert_eq!(said(missing.clone(), Language::English), missing);
        assert_eq!(said("The Lantern Road".into(), Language::Spanish), "The Lantern Road");
    }
}
