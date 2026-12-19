use super::{Connection, Device, DeviceInput, Endpoint, Item, Message, Result, Rules};
use wordperch_store::Sqlite;

impl wordperch_notify_api::push::Push<Sqlite> for crate::Notify {
    #[inline]
    fn valid_device(id: &str) -> bool {
        super::valid_device(id)
    }

    #[inline]
    fn endpoint_form(endpoint: &str, allow_private: bool) -> Result<Endpoint> {
        super::endpoint_form(endpoint, allow_private)
    }

    #[inline]
    fn save(
        db: &Connection,
        principal: &str,
        session: &[u8],
        id: &str,
        input: &DeviceInput,
        rules: Rules,
        now: i64,
    ) -> Result<()> {
        super::save(db, principal, session, id, input, rules, now)
    }

    #[inline]
    fn remove(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<()> {
        super::remove(db, principal, id)
    }

    #[inline]
    fn remove_all(db: &Connection, principal: &str) -> rusqlite::Result<()> {
        super::remove_all(db, principal)
    }

    #[inline]
    fn principals(db: &Connection, now: i64) -> rusqlite::Result<Vec<String>> {
        super::principals(db, now)
    }

    #[inline]
    fn for_principal(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Device>> {
        super::for_principal(db, principal)
    }

    #[inline]
    fn device(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<Device>> {
        super::device(db, principal, id)
    }

    #[inline]
    fn delivered(db: &Connection, device: &Device, through: i64, now: i64) -> rusqlite::Result<()> {
        super::delivered(db, device, through, now)
    }

    #[inline]
    fn failed(db: &Connection, device: &Device, error: &str) -> rusqlite::Result<()> {
        super::failed(db, device, error)
    }

    #[inline]
    fn last_read_at(db: &Connection, principal: &str) -> rusqlite::Result<i64> {
        super::last_read_at(db, principal)
    }

    #[inline]
    fn due(
        device: &Device,
        items: &[Item],
        prefs: &dyn Fn(&str) -> Option<String>,
        last_read_at: i64,
        now: i64,
    ) -> Option<(Vec<Message>, i64)> {
        super::due(device, items, prefs, last_read_at, now)
    }

    #[inline]
    fn test_message(device: &Device, now: i64) -> Message {
        super::test_message(device, now)
    }
}
