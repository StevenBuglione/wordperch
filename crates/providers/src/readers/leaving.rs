use wordperch_providers_api::readers::{Access, Disconnected};
use wordperch_store::Result;

use super::{Agreements, Noted, ReaderProviders};
use crate::unresolved::{self, Unresolved};
use crate::{Disconnection, agreements, questions};

impl ReaderProviders {
    pub async fn disconnect(&self, reader: &str) -> Result<Disconnected> {
        Self::connection(reader)?;
        self.cancel_flows_of(reader);
        self.turns.leave(reader);
        self.accepted(reader);
        let written_ahead = self.provider.ends_access() && self.left(reader, false)?;
        let ended = self.guarded(self.provider.disconnect(reader).await);
        if written_ahead && ended.is_err() {
            self.settled(reader)?;
        }
        let ended = ended?;
        if ended == Disconnection::Unconfirmed {
            self.left(reader, true)?;
            return Ok(Disconnected {
                removed: false,
                access: Some(Access::Unresolved),
            });
        }
        self.forget(reader)?;
        if ended != Disconnection::Absent {
            self.note(reader, Noted::SignedOut);
        }
        if written_ahead && ended != Disconnection::Unresolved {
            self.settled(reader)?;
        }
        Ok(Disconnected {
            removed: true,
            access: match ended {
                Disconnection::Absent => None,
                Disconnection::Removed => Some(Access::Open),
                Disconnection::Revoked => Some(Access::Revoked),
                Disconnection::Unresolved | Disconnection::Unconfirmed => Some(Access::Unresolved),
            },
        })
    }

    fn left(&self, reader: &str, held: bool) -> Result<bool> {
        let Some(store) = &self.store else { return Ok(false) };
        let left = Unresolved {
            provider: self.id().to_owned(),
            label: self.declaration().label.to_string(),
            page: self.access_page.clone(),
            held,
            since: (self.now)(),
        };
        store.write(|db| unresolved::add(db, reader, &left))
    }

    fn settled(&self, reader: &str) -> Result<()> {
        let Some(store) = &self.store else { return Ok(()) };
        store.write(|db| unresolved::settle(db, reader, self.id()))
    }

    pub(super) fn no_longer_held(&self, reader: &str) -> Result<()> {
        let Some(store) = &self.store else { return Ok(()) };
        store.write(|db| unresolved::no_longer_held(db, reader, self.id()))
    }

    fn forget(&self, reader: &str) -> Result<()> {
        self.no_longer_held(reader)?;
        if let Some(store) = &self.store {
            store.write(|db| questions::forget(db, reader, self.id()))?;
        }
        if let Some(Agreements { store, .. }) = &self.agreements {
            store.write(|db| agreements::forget(db, reader, self.id()))?;
        }
        Ok(())
    }
}
