use super::{Device, Message, Options, Outcome, VapidKey};
use wordperch_store::Sqlite;

impl wordperch_notify_api::sender::Sender<Sqlite> for crate::Notify {
    #[inline]
    fn send(
        options: &Options,
        device: &Device,
        message: &Message,
        vapid: &VapidKey,
        now: i64,
    ) -> impl ::core::future::Future<Output = (Outcome, Option<String>)> + Send {
        super::send(options, device, message, vapid, now)
    }
}
