use std::borrow::Cow;

use regex::{Match, Regex, Replacer};

#[derive(Debug)]
pub(crate) struct Pattern(Option<Regex>);

impl Pattern {
    pub(crate) fn new(text: &str) -> Self {
        Self(Regex::new(text).ok())
    }

    #[inline]
    pub(crate) fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    pub(crate) fn find_iter<'t>(&self, text: &'t str) -> impl Iterator<Item = Match<'t>> {
        self.0.iter().flat_map(move |regex| regex.find_iter(text))
    }

    pub(crate) fn replace_all<'t, R: Replacer>(&self, text: &'t str, with: R) -> Cow<'t, str> {
        self.0
            .as_ref()
            .map_or(Cow::Borrowed(text), |regex| regex.replace_all(text, with))
    }
}
