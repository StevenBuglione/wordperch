use std::collections::HashMap;
use std::sync::Mutex;

use tokio::sync::watch;

use super::lock;

#[derive(Default)]
pub(super) struct Leaving(Mutex<HashMap<String, watch::Sender<u64>>>);

impl Leaving {
    pub(super) fn watch(&self, reader: &str) -> watch::Receiver<u64> {
        lock(&self.0).entry(reader.to_owned()).or_default().subscribe()
    }

    pub(super) fn ask(&self, reader: &str) {
        if let Some(calls) = lock(&self.0).get(reader) {
            calls.send_modify(|asked| *asked += 1);
        }
    }
}
