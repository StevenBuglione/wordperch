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

    pub const fn words(self) -> &'static str {
        match self {
            Self::Books => "See the books you can open",
            Self::Reading => "See what you read and how far you are",
            Self::Notes => "See your highlights and notes",
            Self::Passages => "Read the parts of a book you have read",
            Self::ChangeBooks => "Change how books are listed. You can undo it",
            Self::Shelve => "Put books in a collection you choose. You can undo it",
            Self::Write => "Add to one page in your notes, its own. You can undo it",
            Self::Message => "Send you a message, once a day at most unless you allow more",
            Self::Send => "Send what you write to a place you choose",
            Self::Ask => "Use your AI account, within the limit you set",
        }
    }
}
