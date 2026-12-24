use serde::Serialize;
use wordperch_core::db::Db;

use crate::reader::Grant;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub code: String,
    pub username: String,
    pub expires_at: i64,
}

#[derive(Clone, Copy)]
pub struct Enrollment<'a> {
    pub username: &'a str,
    pub password: &'a str,
    pub invitation: &'a str,
    pub reader_session: Option<&'a str>,
}

pub struct Enrolled {
    pub token: String,
    pub recovery_code: String,
}

#[derive(Clone, Copy)]
pub struct NewAccount<'a> {
    pub token: &'a str,
    pub username: &'a str,
    pub password: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Passkey,
    Outside,
}

#[derive(Clone, Copy)]
pub enum OwnProof<'a> {
    Password(&'a str),
    TrustedDevice(&'a str),
}

#[derive(Clone, Copy)]
pub struct NewPassword<'a> {
    pub token: &'a str,
    pub proof: OwnProof<'a>,
    pub password: &'a str,
}

pub struct Renewed {
    pub principal: String,
    pub recovery_code: String,
    pub ended: Vec<[u8; 32]>,
}

pub trait Local<D: Db> {
    fn invite(
        tx: &D::Tx<'_>,
        owner: Option<&str>,
        username: Option<&str>,
        reader: Option<&str>,
        now: i64,
    ) -> Result<Invitation, D::Failure>;
    fn enroll(store: &D::Store, request: Enrollment<'_>, now: i64) -> Result<Enrolled, D::Failure>;
    fn finish(store: &D::Store, request: NewAccount<'_>, now: i64) -> Result<String, D::Failure>;
    fn keep_earlier_sessions(tx: &D::Tx<'_>) -> Result<usize, D::Failure>;
    fn login(store: &D::Store, username: &str, password: &str, now: i64) -> Result<String, D::Failure>;
    fn recover(store: &D::Store, username: &str, code: &str, password: &str, now: i64) -> Result<String, D::Failure>;
    fn choose_password(store: &D::Store, request: NewPassword<'_>, now: i64) -> Result<Renewed, D::Failure>;
    fn revoke(tx: &D::Tx<'_>, token: &str, now: i64) -> Result<String, D::Failure>;
    fn enrolled(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn unnamed(db: &D::Conn) -> Result<bool, D::Failure>;
    fn username(db: &D::Conn, reader: &str) -> Result<Option<String>, D::Failure>;
    fn profile(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Grant, D::Failure>;
}

impl std::fmt::Debug for Enrolled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrolled").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for NewAccount<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewAccount").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Enrollment<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrollment").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for OwnProof<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Password(_) => "Password",
            Self::TrustedDevice(_) => "TrustedDevice",
        })
    }
}

impl std::fmt::Debug for NewPassword<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewPassword").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Renewed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renewed").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::{Enrolled, Enrollment, NewAccount, NewPassword, OwnProof, Renewed};
    use std::fmt::Debug;

    const PASSWORD: &str = "made-up-password";
    const NEXT_PASSWORD: &str = "made-up-next-password";
    const TOKEN: &str = "made-up-token";
    const SESSION: &str = "made-up-session";
    const INVITATION: &str = "made-up-invitation";
    const RECOVERY: &str = "made-up-recovery-code";
    const ENDED: [u8; 32] = [251; 32];

    fn hides(value: &impl Debug, secrets: &[&str]) {
        for printed in [format!("{value:?}"), format!("{value:#?}")] {
            for secret in secrets {
                assert!(!printed.contains(secret), "{secret} is in {printed}");
            }
        }
    }

    #[test]
    fn printing_an_account_request_or_its_answer_never_shows_a_secret() {
        let enrollment = Enrollment {
            username: "ada",
            password: PASSWORD,
            invitation: INVITATION,
            reader_session: Some(SESSION),
        };
        hides(&enrollment, &[PASSWORD, INVITATION, SESSION]);
        let enrolled = Enrolled {
            token: TOKEN.to_owned(),
            recovery_code: RECOVERY.to_owned(),
        };
        hides(&enrolled, &[TOKEN, RECOVERY]);
        let account = NewAccount {
            token: TOKEN,
            username: "ada",
            password: PASSWORD,
        };
        hides(&account, &[TOKEN, PASSWORD]);
        for proof in [OwnProof::Password(PASSWORD), OwnProof::TrustedDevice(SESSION)] {
            hides(&proof, &[PASSWORD, SESSION]);
            let change = NewPassword {
                token: TOKEN,
                proof,
                password: NEXT_PASSWORD,
            };
            hides(&change, &[TOKEN, PASSWORD, SESSION, NEXT_PASSWORD]);
        }
        let renewed = Renewed {
            principal: "ada".to_owned(),
            recovery_code: RECOVERY.to_owned(),
            ended: vec![ENDED],
        };
        hides(&renewed, &[RECOVERY, "251"]);
    }
}
