use serde_json::{Value, json};

use super::Live;

impl Live<'_> {
    pub(super) fn connected(&self) -> Value {
        let mut connected = json!({"type": "connected"});
        if self.numbered {
            connected = json!({"type": "connected", "numbered": true, "actions": self.actions.gate.offered()});
        }
        if self.microphone.live()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("live".to_owned(), true.into());
        }
        if self.shows
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("shows".to_owned(), self.board.shows().into());
        }
        if self.thinks
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("thinks".to_owned(), true.into());
        }
        if self.saver.saves()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("saves".to_owned(), true.into());
        }
        connected
    }

    pub(super) fn ended(&self, reason: &str, seconds: u64) -> Value {
        let mut ended = json!({"type": "ended", "reason": reason, "seconds": seconds});
        if let Some(fields) = ended.as_object_mut().filter(|_| self.shows) {
            fields.insert("turns".to_owned(), self.board.turns().into());
        }
        ended
    }
}
