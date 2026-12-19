use super::{Aead, Connection, Result, VapidKey};
use wordperch_store::Sqlite;

impl wordperch_notify_api::vapid::Vapid<Sqlite> for crate::Notify {
    #[inline]
    fn get_or_create(tx: &Connection, aead: &Aead) -> Result<VapidKey> {
        super::get_or_create(tx, aead)
    }
}
