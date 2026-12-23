use std::fmt;
use std::sync::{Mutex, PoisonError};

use crate::passkeys::Confirmed;

pub const LINK_AFTER_CODE_SECONDS: i64 = 5 * 60;

struct Redeemed {
    owner: [u8; 32],
    reader: Confirmed,
    until: i64,
}

impl Redeemed {
    fn by(&self, owner: &[u8; 32], session: &[u8; 32], now: i64) -> bool {
        self.owner == *owner && self.reader.session == *session && now < self.until
    }
}

#[derive(Default)]
pub struct RedeemedCode(Mutex<Option<Redeemed>>);

impl fmt::Debug for RedeemedCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedeemedCode").finish_non_exhaustive()
    }
}

impl RedeemedCode {
    pub fn replace(&self, owner: [u8; 32], reader: Option<Confirmed>, now: i64) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = reader.map(|reader| Redeemed {
            owner,
            reader,
            until: now + LINK_AFTER_CODE_SECONDS,
        });
    }

    #[must_use]
    pub fn waits(&self, owner: &[u8; 32], session: &[u8; 32], now: i64) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|redeemed| redeemed.by(owner, session, now))
    }

    #[must_use]
    pub fn take(&self, owner: &[u8; 32], session: &[u8; 32], now: i64) -> Option<Confirmed> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take_if(|redeemed| redeemed.by(owner, session, now))
            .map(|redeemed| redeemed.reader)
    }
}

#[cfg(test)]
mod tests {
    use super::{LINK_AFTER_CODE_SECONDS, RedeemedCode};
    use crate::passkeys::Confirmed;

    const OWNER: [u8; 32] = [1; 32];
    const PHONE: [u8; 32] = [2; 32];
    const OTHER: [u8; 32] = [3; 32];
    const NOW: i64 = 1_000;

    fn reader() -> Confirmed {
        Confirmed {
            principal: "ada".to_owned(),
            session: PHONE,
        }
    }

    #[test]
    fn a_code_proves_one_link_from_the_two_sessions_it_was_entered_in() {
        let code = RedeemedCode::default();
        assert_eq!(code.take(&OWNER, &PHONE, NOW), None);
        code.replace(OWNER, Some(reader()), NOW);
        for (owner, session) in [(&OTHER, &PHONE), (&OWNER, &OTHER), (&PHONE, &OWNER)] {
            assert!(!code.waits(owner, session, NOW));
            assert_eq!(code.take(owner, session, NOW), None);
        }
        assert!(code.waits(&OWNER, &PHONE, NOW));
        assert_eq!(code.take(&OWNER, &PHONE, NOW), Some(reader()));
        assert!(!code.waits(&OWNER, &PHONE, NOW));
        assert_eq!(code.take(&OWNER, &PHONE, NOW), None);
    }

    #[test]
    fn it_stops_counting_after_five_minutes_or_when_another_code_is_entered() {
        let code = RedeemedCode::default();
        code.replace(OWNER, Some(reader()), NOW);
        assert!(code.waits(&OWNER, &PHONE, NOW + LINK_AFTER_CODE_SECONDS - 1));
        assert_eq!(code.take(&OWNER, &PHONE, NOW + LINK_AFTER_CODE_SECONDS), None);
        code.replace(OTHER, None, NOW);
        assert_eq!(code.take(&OWNER, &PHONE, NOW), None);
    }
}
