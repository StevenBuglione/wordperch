pub trait Db: 'static {
    type Conn;
    type Tx<'c>;
    type Store;
    type Error;
    type Failure;
}
