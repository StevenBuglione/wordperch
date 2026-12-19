use std::net::SocketAddr;
use std::time::Duration;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    Push { allow_private: bool },
    Webhook { allow_private: bool },
}

#[derive(Debug, Clone)]
pub struct Checked {
    pub host: String,
    pub addresses: Vec<SocketAddr>,
}

pub trait Guard<D: Db> {
    type Client;
    fn client(connect: Duration, timeout: Duration) -> Option<Self::Client>;
    fn check(host: &str, port: u16, policy: Policy) -> impl ::core::future::Future<Output = Option<Checked>> + Send;
}
