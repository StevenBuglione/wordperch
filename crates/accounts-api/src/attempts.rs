use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use crate::admin_trust::{LOCKED_SECONDS, MAX_FAILURES};

const REMEMBERED: usize = 4096;

struct Tried {
    failures: i64,
    until: i64,
}

#[derive(Default)]
pub struct Attempts(Mutex<HashMap<[u8; 32], Tried>>);

impl fmt::Debug for Attempts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attempts").finish_non_exhaustive()
    }
}

impl Attempts {
    #[must_use]
    pub fn begin(&self, session: [u8; 32], now: i64) -> bool {
        let mut tried = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tried.retain(|_, tried| now < tried.until);
        if !tried.contains_key(&session) && tried.len() >= REMEMBERED {
            return false;
        }
        let tried = tried.entry(session).or_insert(Tried { failures: 0, until: 0 });
        if tried.failures >= MAX_FAILURES {
            return false;
        }
        tried.failures += 1;
        tried.until = now + LOCKED_SECONDS;
        true
    }

    pub fn proved(&self, session: &[u8; 32]) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(session);
    }
}

#[cfg(test)]
mod tests {
    use super::{Attempts, LOCKED_SECONDS, MAX_FAILURES};

    const PHONE: [u8; 32] = [1; 32];
    const OTHER: [u8; 32] = [2; 32];
    const NOW: i64 = 1_000;

    #[test]
    fn a_sign_in_waits_after_too_many_wrong_passwords() {
        let attempts = Attempts::default();
        for _ in 0..MAX_FAILURES {
            assert!(attempts.begin(PHONE, NOW));
        }
        assert!(!attempts.begin(PHONE, NOW));
        assert!(attempts.begin(OTHER, NOW));
        assert!(!attempts.begin(PHONE, NOW + LOCKED_SECONDS - 1));
        assert!(attempts.begin(PHONE, NOW + LOCKED_SECONDS));
    }

    #[test]
    fn a_right_password_clears_the_earlier_mistakes() {
        let attempts = Attempts::default();
        for _ in 1..MAX_FAILURES {
            assert!(attempts.begin(PHONE, NOW));
        }
        attempts.proved(&PHONE);
        for _ in 0..MAX_FAILURES {
            assert!(attempts.begin(PHONE, NOW));
        }
    }
}
