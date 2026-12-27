use std::time::Instant;

use serde_json::{Value, json};
use wordperch_voice_api::LiveTools as _;

use super::helper::Helper;
use super::opens::READING;
use super::{Live, Wire, dropped, now};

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
        if self.board.cards()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("cards".to_owned(), true.into());
        }
        if self.saver.saves()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("saves".to_owned(), true.into());
        }
        if let (Some(opens), Some(fields)) = (&self.opens, connected.as_object_mut()) {
            fields.insert("purpose".to_owned(), opens.purpose.code().into());
            fields.insert("speaksFirst".to_owned(), opens.first().into());
        }
        if self.board.follows()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("pages".to_owned(), true.into());
        }
        connected
    }

    pub(super) fn ended(&self, reason: &str, seconds: u64) -> Value {
        let mut ended = json!({"type": "ended", "reason": reason, "seconds": seconds});
        if let Some(fields) = ended.as_object_mut().filter(|_| self.shows) {
            fields.insert("turns".to_owned(), self.board.turns().into());
        }
        if let Some(fields) = ended.as_object_mut().filter(|_| reason == READING) {
            let at = &self.actions.at;
            fields.insert("place".to_owned(), json!({"href": at.href, "offset": at.offset}));
        }
        ended
    }

    pub(super) async fn still_allowed(&mut self, socket: &impl Wire) -> Option<&'static str> {
        if now() < self.recheck_at {
            return None;
        }
        self.recheck_at = now() + self.limits.recheck;
        self.lost = (self.actions.reading.lost)();
        let lost = self.lost?;
        dropped(socket, lost.code(), lost.words()).await
    }

    pub(super) async fn caught(&mut self, socket: &impl Wire) -> Option<&'static str> {
        if !self.catching.missed(Instant::now()) {
            return None;
        }
        self.recheck_at = 0;
        let ending = self.still_allowed(socket).await;
        if ending.is_none() {
            tracing::info!(voice = self.about.provider, "heard but no turn");
            socket.text(&json!({"type": "missed"})).await;
        }
        ending
    }

    pub(super) async fn waited(
        &mut self,
        socket: &mut impl Wire,
        idle_until: i64,
        end_at: i64,
    ) -> Option<&'static str> {
        let at = now();
        if at >= end_at {
            return Some("time_limit");
        }
        if at >= idle_until && !self.helper.as_ref().is_some_and(Helper::busy) {
            return Some("idle");
        }
        if self.microphone.expired(at) {
            self.microphone.close();
            socket.text(&json!({"type": "heard", "text": "", "final": true})).await;
        }
        None
    }
}
