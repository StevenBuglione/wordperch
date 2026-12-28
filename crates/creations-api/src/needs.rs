#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    Books,
    Reading,
    Notes,
    Passages,
    ChangeBooks,
    Shelve,
    Write,
    Message,
    Send,
    Ask,
}

impl Need {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Books => "books:read",
            Self::Reading => "reading:read",
            Self::Notes => "notes:read",
            Self::Passages => "passages:read",
            Self::ChangeBooks => "books:change",
            Self::Shelve => "collections:change",
            Self::Write => "notes:add",
            Self::Message => "message",
            Self::Send => "send",
            Self::Ask => "ai:ask",
        }
    }
}
