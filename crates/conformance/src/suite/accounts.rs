use anyhow::ensure;
use serde_json::{Value, json};

use super::{Context, cookie, text};
use crate::client::As;
use crate::json::Lookup as _;

pub(super) const INVITE: &str = "/api/v2/admin/account-invitations";
pub(super) const ENROLL: &str = "/api/v2/auth/enroll";
pub(super) const SIGN_IN: &str = "/api/v2/auth/wordperch";
pub(super) const PASSPHRASE: &str = "Nine quiet lamps along the quay.";
const KAVITA: &str = "/api/v2/me/credentials/library/kavita";

pub(super) fn credentials(username: &str) -> Value {
    json!({"username": username, "password": PASSPHRASE})
}

pub(super) fn enrollment(username: &str, invitation: &str) -> Value {
    json!({"username": username, "password": PASSPHRASE, "invitation": invitation})
}

impl Context<'_> {
    pub(super) fn invite(&self, owner: &str, username: &str) -> anyhow::Result<String> {
        let invited = self
            .client
            .post(As::Cookie(owner), INVITE, &json!({"username": username}))?
            .expect(200)?;
        text(invited.json()?, "code")
    }

    pub(super) fn enroll(&self, owner: &str, username: &str) -> anyhow::Result<String> {
        let code = self.invite(owner, username)?;
        self.pace("reader-sign-in", 1)?;
        let made = self
            .client
            .post(As::Nobody, ENROLL, &enrollment(username, &code))?
            .expect(200)?;
        cookie(&made, "wordperch-reader")
    }

    pub(super) fn connect(&self, session: &str, key: &str) -> anyhow::Result<()> {
        let connected = self
            .client
            .put(As::Cookie(session), KAVITA, &json!({"secret": key}))?
            .expect(200)?;
        ensure!(
            connected.json()?.at("state") == "linked",
            "not connected: {}",
            connected.json()?
        );
        Ok(())
    }

    pub(super) fn sign_in(&self, username: &str) -> anyhow::Result<String> {
        self.pace("reader-sign-in", 1)?;
        let signed = self
            .client
            .post(As::Nobody, SIGN_IN, &credentials(username))?
            .expect(200)?;
        cookie(&signed, "wordperch-reader")
    }
}
