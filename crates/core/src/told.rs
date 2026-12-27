use std::borrow::Cow;

use crate::language::Language;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    english: Cow<'static, str>,
    spanish: Cow<'static, str>,
}

impl Told {
    pub fn said<T: Into<Cow<'static, str>>>(words: impl Fn(Language) -> T) -> Self {
        Self {
            english: words(Language::English).into(),
            spanish: words(Language::Spanish).into(),
        }
    }

    #[must_use]
    pub fn pick(&self, language: Language) -> &str {
        language.pick(&self.english, &self.spanish)
    }
}

impl From<Cow<'static, str>> for Told {
    fn from(words: Cow<'static, str>) -> Self {
        Self {
            english: words.clone(),
            spanish: words,
        }
    }
}

impl From<&'static str> for Told {
    fn from(words: &'static str) -> Self {
        Cow::Borrowed(words).into()
    }
}

impl From<String> for Told {
    fn from(words: String) -> Self {
        Cow::<'static, str>::Owned(words).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_told_in_the_language_asked_for() {
        let told = Told::said(|language| language.pick("Two books", "Dos libros"));
        assert_eq!(told.pick(Language::English), "Two books");
        assert_eq!(told.pick(Language::Spanish), "Dos libros");
    }

    #[test]
    fn words_of_someone_else_stay_as_they_wrote_them() {
        let told = Told::from("Nothing is kept.");
        for language in Language::ALL {
            assert_eq!(told.pick(language), "Nothing is kept.");
        }
    }
}
