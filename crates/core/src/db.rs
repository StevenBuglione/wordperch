pub trait Db: 'static {
    type Conn;
    type Store;
    type Error;
}
