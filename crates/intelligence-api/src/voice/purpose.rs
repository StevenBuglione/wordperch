#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    CatchUp,
    Remember,
}

impl Purpose {
    pub const ALL: [Self; 2] = [Self::CatchUp, Self::Remember];

    pub const fn code(self) -> &'static str {
        match self {
            Self::CatchUp => "catchUp",
            Self::Remember => "remember",
        }
    }

    pub fn known(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|purpose| purpose.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recap {
    pub purpose: Purpose,
    pub words: String,
}

pub const NOTHING_READ: &str = "nothing_read_yet";
pub(super) const UNKNOWN: &str = "This WordPerch server doesn't know that way to start a conversation. Update the \
server, then try again.";
pub(super) const NO_BOOK: &str = "Open this conversation from a book, in the latest WordPerch.";
