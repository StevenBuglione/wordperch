pub trait Db: 'static {
    type Conn;
    type Tx<'c>;
    type Store;
    type Error;
    type Failure;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Internal(pub &'static str);
