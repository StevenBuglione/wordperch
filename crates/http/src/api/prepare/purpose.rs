#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Purpose {
    Opening,
    Background,
    NextInSeries,
}

impl Purpose {
    pub(super) fn opens(self) -> bool {
        self == Self::Opening
    }
}
