#[derive(Debug, Clone, Copy)]
pub(in crate::api) enum Pick<'a> {
    First,
    Reading,
    Edition(&'a str),
    Copy(&'a str),
}

impl Pick<'_> {
    pub(super) fn edition(self) -> Option<String> {
        match self {
            Self::Edition(edition) => Some(edition.to_owned()),
            Self::First | Self::Reading | Self::Copy(_) => None,
        }
    }

    pub(super) fn allows(self, copy: &str) -> bool {
        !matches!(self, Self::Copy(wanted) if wanted != copy)
    }
}
