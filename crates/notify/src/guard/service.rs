use super::{Checked, Policy};
use wordperch_store::Sqlite;

impl wordperch_notify_api::guard::Guard<Sqlite> for crate::Notify {
    type Client = super::Client;

    #[inline]
    fn client(connect: super::Duration, timeout: super::Duration) -> Option<super::Client> {
        super::client(connect, timeout)
    }

    #[inline]
    fn check(host: &str, port: u16, policy: Policy) -> impl ::core::future::Future<Output = Option<Checked>> + Send {
        super::check(host, port, policy)
    }
}
