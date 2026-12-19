pub mod session;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    pub book: String,
    pub href: String,
    pub offset: i32,
    pub spoken: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    Open(Open),
    Denied(&'static str, &'static str),
    Dropped,
}
