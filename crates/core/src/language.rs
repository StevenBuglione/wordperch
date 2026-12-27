#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Spanish];

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
        }
    }

    #[must_use]
    pub fn of(code: Option<&str>) -> Self {
        let known = Self::ALL.into_iter().find(|language| Some(language.code()) == code);
        known.unwrap_or_default()
    }

    pub fn pick<T>(self, english: T, spanish: T) -> T {
        match self {
            Self::English => english,
            Self::Spanish => spanish,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_found_by_its_code_and_english_is_the_rest() {
        for language in Language::ALL {
            assert_eq!(Language::of(Some(language.code())), language);
        }
        assert_eq!(Language::of(Some("fr")), Language::English);
        assert_eq!(Language::of(None), Language::English);
    }
}
