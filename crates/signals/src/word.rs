use std::fmt;

use crate::clean;
use crate::hub::Development;

const NAME: usize = 80;
pub const CONTENT: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Label(&'static str);

impl Label {
    pub const fn new(text: &'static str) -> Self {
        Self(text)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl From<&'static str> for Label {
    fn from(text: &'static str) -> Self {
        Self(text)
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name(Box<str>);

impl Name {
    pub fn of(text: &str) -> Self {
        let plain = !text.is_empty()
            && text.len() <= NAME
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:/@-".contains(&b))
            && !clean::looks_secret(text);
        Self(if plain { text } else { "other" }.into())
    }

    pub fn model(text: &str) -> Self {
        let checked = Self::of(&text.replacen(',', ".", 1));
        if checked.as_str() == "other" {
            checked
        } else {
            Self(text.into())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Id(Box<str>);

impl Id {
    pub fn of(_: &Development, text: &str) -> Option<Self> {
        let plain =
            clean::uuid(text) || (!text.is_empty() && text.len() <= 20 && text.bytes().all(|b| b.is_ascii_digit()));
        plain.then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Content(Box<str>);

impl Content {
    pub fn of(_: &Development, text: &str) -> Self {
        let cleaned = clean::text(text);
        if cleaned.len() <= CONTENT {
            return Self(cleaned.into());
        }
        let end = cleaned.floor_char_boundary(CONTENT);
        let (kept, rest) = cleaned.split_at(end);
        Self(format!("{kept}… ({} more bytes)", rest.len()).into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Content({} bytes)", self.0.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_kept_and_a_sentence_or_a_key_is_not() {
        for (text, kept) in [
            ("iPhone17,1", "iPhone17,1"),
            ("Pixel-9-Pro", "Pixel-9-Pro"),
            ("a,b,c", "other"),
            ("Mae's phone", "other"),
            ("q7Jx0aVb3TzNcW5rYpLm8sKdHf2GuEi4oXy6BnAQwZt", "other"),
        ] {
            assert_eq!(Name::model(text).as_str(), kept);
        }
    }

    #[test]
    fn a_name_is_an_identifier_or_nothing() {
        for name in [
            "claude",
            "openrouter/anthropic:free",
            "books.wordperch.open-library",
            "1.4.2",
        ] {
            assert_eq!(Name::of(name).as_str(), name);
        }
        for text in [
            "",
            "two words",
            "q7Jx0aVb3TzNcW5rYpLm8sKdHf2GuEi4oXy6BnAQwZt",
            "sk-or-v1-abcdefgh",
            "BCDF2345",
            "naïve",
        ] {
            assert_eq!(Name::of(text).as_str(), "other", "{text}");
        }
    }

    #[test]
    fn content_is_cleaned_and_cut() {
        let development = Development::for_tests();
        let content = Content::of(&development, &format!("password=abc\n{}", "é".repeat(CONTENT)));
        assert!(content.as_str().starts_with("password=[removed]\né"));
        assert!(content.as_str().ends_with("more bytes)"));
        assert!(content.as_str().len() < CONTENT + 40);
        assert!(!format!("{content:?}").contains('é'));
    }
}
