use wordperch_store::Result;

use super::begun::Handoff;
use super::{ReaderProviders, key, lock};

const ENDINGS: [&str; 4] = ["connected", "refused", "expired", "cancelled"];

impl ReaderProviders {
    pub fn handed(&self, reader: &str, reference: &str) -> &'static str {
        self.prune();
        lock(&self.open.handoffs)
            .get(&key(reference))
            .filter(|held| held.owner == reader && matches(held, reference))
            .map_or("expired", |held| held.ended.unwrap_or("waiting"))
    }

    pub(super) fn taken(&self, reader: &str, reference: &str) -> Result<()> {
        let mut handoffs = lock(&self.open.handoffs);
        let held = handoffs
            .get_mut(&key(reference))
            .filter(|held| held.open() && matches(held, reference))
            .ok_or_else(|| self.code("handoff_invalid"))?;
        if held.owner != reader {
            held.ended = Some("cancelled");
            return Err(self.code("handoff_other_reader"));
        }
        held.redeemed = true;
        Ok(())
    }

    pub(super) fn goes_on(&self, reader: &str, flow: &str, expires: i64) {
        for held in lock(&self.open.handoffs).values_mut() {
            if held.owner == reader && held.redeemed && held.ended != Some("connected") {
                held.flow = Some(flow.to_owned());
                held.ended = None;
                held.expires = expires;
            }
        }
    }

    pub(super) fn over(&self, flow: &str, state: &str) {
        let ended = ENDINGS.into_iter().find(|ending| *ending == state).unwrap_or("refused");
        for held in lock(&self.open.handoffs).values_mut() {
            if held.flow.as_deref() == Some(flow) {
                held.ended = Some(ended);
            }
        }
    }
}

fn matches(held: &Handoff, reference: &str) -> bool {
    wordperch_crypto::tokens::verifier_matches(reference, &held.digest)
}
