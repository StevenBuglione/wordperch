use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use wordperch_crypto::tokens::{pairing_code, secret_token, verifier, verifier_matches};

pub const REQUEST_SECONDS: i64 = 600;
pub const LONGEST_ACCESS_DAYS: i32 = 90;
const MOST_WAITING: usize = 20;

pub const INVALID: &str = "agent_request_invalid";
pub const PENDING: &str = "agent_request_pending";
pub const REFUSED: &str = "agent_request_refused";
pub const LIMIT: &str = "agent_request_limit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allowed { days: i32 },
    Refused,
}

pub struct Offer {
    pub id: String,
    pub code: String,
    pub proof: String,
    pub expires_at: i64,
}

impl fmt::Debug for Offer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Offer").field("id", &self.id).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Granted {
    pub name: String,
    pub days: i32,
}

struct Waiting {
    name: String,
    code: String,
    proof: [u8; 32],
    expires_at: i64,
    decision: Option<Decision>,
}

#[derive(Default)]
pub struct AgentRequests(Mutex<HashMap<String, Waiting>>);

impl fmt::Debug for AgentRequests {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AgentRequests").finish_non_exhaustive()
    }
}

impl AgentRequests {
    fn held(&self, now: i64) -> MutexGuard<'_, HashMap<String, Waiting>> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|_, waiting| now < waiting.expires_at);
        held
    }

    pub fn ask(&self, id: String, name: String, now: i64) -> Result<Offer, &'static str> {
        let mut held = self.held(now);
        if held.len() >= MOST_WAITING {
            return Err(LIMIT);
        }
        let proof = secret_token().map_err(|_| LIMIT)?;
        let code = pairing_code().map_err(|_| LIMIT)?;
        if held.values().any(|waiting| waiting.code == code) {
            return Err(LIMIT);
        }
        let expires_at = now + REQUEST_SECONDS;
        held.insert(
            id.clone(),
            Waiting {
                name,
                code: code.clone(),
                proof: verifier(&proof),
                expires_at,
                decision: None,
            },
        );
        Ok(Offer {
            id,
            code,
            proof,
            expires_at,
        })
    }

    pub fn inspect(&self, code: &str, now: i64) -> Result<Asking, &'static str> {
        self.held(now)
            .iter()
            .find(|(_, waiting)| waiting.code == code && waiting.decision.is_none())
            .map(|(id, waiting)| Asking {
                id: id.clone(),
                name: waiting.name.clone(),
                expires_at: waiting.expires_at,
            })
            .ok_or(INVALID)
    }

    pub fn decide(&self, id: &str, code: &str, decision: Decision, now: i64) -> Result<(), &'static str> {
        let mut held = self.held(now);
        let waiting = held
            .get_mut(id)
            .filter(|waiting| waiting.code == code && waiting.decision.is_none())
            .ok_or(INVALID)?;
        waiting.decision = Some(decision);
        Ok(())
    }

    pub fn take(&self, id: &str, proof: &str, now: i64) -> Result<Granted, &'static str> {
        let mut held = self.held(now);
        let waiting = held
            .get(id)
            .filter(|waiting| verifier_matches(proof, &waiting.proof))
            .ok_or(INVALID)?;
        let decision = waiting.decision.ok_or(PENDING)?;
        let name = waiting.name.clone();
        held.remove(id);
        match decision {
            Decision::Allowed { days } => Ok(Granted { name, days }),
            Decision::Refused => Err(REFUSED),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000;

    fn asked(requests: &AgentRequests, id: &str) -> Offer {
        requests.ask(id.to_owned(), "Agent on study".to_owned(), NOW).unwrap()
    }

    #[test]
    fn an_agent_gets_its_answer_once_and_only_with_its_own_proof() {
        let requests = AgentRequests::default();
        let offer = asked(&requests, "a");
        assert_eq!(requests.take("a", &offer.proof, NOW), Err(PENDING));
        assert_eq!(requests.inspect(&offer.code, NOW).unwrap().name, "Agent on study");
        let allowed = Decision::Allowed { days: 30 };
        assert_eq!(requests.decide("a", "WRONGONE", allowed, NOW), Err(INVALID));
        requests.decide("a", &offer.code, allowed, NOW).unwrap();
        assert_eq!(requests.decide("a", &offer.code, Decision::Refused, NOW), Err(INVALID));
        assert_eq!(requests.inspect(&offer.code, NOW), Err(INVALID));
        assert_eq!(requests.take("a", &offer.code, NOW), Err(INVALID));
        assert_eq!(requests.take("a", &offer.proof, NOW).unwrap().days, 30);
        assert_eq!(requests.take("a", &offer.proof, NOW), Err(INVALID));
    }

    #[test]
    fn a_refusal_and_a_late_answer_give_nothing() {
        let requests = AgentRequests::default();
        let offer = asked(&requests, "a");
        requests.decide("a", &offer.code, Decision::Refused, NOW).unwrap();
        assert_eq!(requests.take("a", &offer.proof, NOW), Err(REFUSED));
        let offer = asked(&requests, "b");
        let late = NOW + REQUEST_SECONDS;
        let allowed = Decision::Allowed { days: 1 };
        assert_eq!(requests.decide("b", &offer.code, allowed, late), Err(INVALID));
        assert_eq!(requests.take("b", &offer.proof, late), Err(INVALID));
    }

    #[test]
    fn strangers_can_leave_only_so_many_requests_and_no_code_is_printed() {
        let requests = AgentRequests::default();
        let offer = asked(&requests, "first");
        for number in 1..MOST_WAITING {
            asked(&requests, &number.to_string());
        }
        assert_eq!(requests.ask("z".to_owned(), "x".to_owned(), NOW).unwrap_err(), LIMIT);
        requests
            .ask("z".to_owned(), "x".to_owned(), NOW + REQUEST_SECONDS)
            .unwrap();
        let printed = format!("{offer:?} {requests:?}");
        assert!(!printed.contains(&offer.code) && !printed.contains(&offer.proof));
    }
}
