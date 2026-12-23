use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Thinking {
    Full,
    Summary,
    #[default]
    Steps,
}

impl Thinking {
    pub const fn shown(declared: Option<Self>, reasons: bool) -> Self {
        match declared {
            Some(form) if reasons => form,
            None if reasons => Self::Full,
            Some(_) | None => Self::Steps,
        }
    }

    pub const fn has_words(self) -> bool {
        matches!(self, Self::Full | Self::Summary)
    }

    pub const fn is_summary(self) -> bool {
        matches!(self, Self::Summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_shows_only_what_it_declares_and_can_send() {
        for form in [Thinking::Full, Thinking::Summary, Thinking::Steps] {
            assert_eq!(Thinking::shown(Some(form), true), form);
            assert_eq!(Thinking::shown(Some(form), false), Thinking::Steps);
        }
        assert_eq!(
            Thinking::shown(None, true),
            Thinking::Full,
            "a package from before the forms had names"
        );
        assert_eq!(Thinking::shown(None, false), Thinking::Steps);
        assert!(!Thinking::Steps.has_words() && Thinking::Summary.has_words() && Thinking::Full.has_words());
        assert!(Thinking::Summary.is_summary() && !Thinking::Full.is_summary());
    }
}
