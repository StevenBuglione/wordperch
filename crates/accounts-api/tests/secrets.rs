use std::fmt::Debug;

use wordperch_accounts_api::local::{Enrolled, Enrollment, Invitation, NewAccount, NewPassword, OwnProof, Renewed};
use wordperch_accounts_api::oidc::{Authorization, Identity, Refresh};
use wordperch_accounts_api::oidc_sign_in::{Pending, Started};
use wordperch_accounts_api::owner::Claim;
use wordperch_accounts_api::provider_sessions::SignIn;
use wordperch_accounts_api::standing::Caller;
use wordperch_accounts_api::vault::{Entry, OPENROUTER, Swap};
use wordperch_accounts_api::{display, identity, keys, reading_apps};

const PASSWORD: &str = "made-up-password";
const NEXT_PASSWORD: &str = "made-up-next-password";
const TOKEN: &str = "made-up-token";
const SESSION: &str = "made-up-session";
const CODE: &str = "made-up-code";
const RECOVERY: &str = "made-up-recovery-code";
const PROOF: &str = "made-up-proof";
const KEY: &str = "made-up-key";
const NEXT_KEY: &str = "made-up-next-key";
const VERIFIER: &str = "made-up-verifier";
const NONCE: &str = "made-up-nonce";
const STATE: &str = "made-up-state";
const BINDING: &str = "made-up-binding";
const CLAIM: &str = "made-up-claim";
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
    let invitation = Invitation {
        code: CODE.to_owned(),
        username: "ada".to_owned(),
        expires_at: 1,
    };
    hides(&invitation, &[CODE]);
    let enrollment = Enrollment {
        username: "ada",
        password: PASSWORD,
        invitation: CODE,
        reader_session: Some(SESSION),
    };
    hides(&enrollment, &[PASSWORD, CODE, SESSION]);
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

#[test]
fn printing_a_session_or_a_tv_code_never_shows_it() {
    hides(&Claim::Success(SESSION.to_owned()), &[SESSION]);
    hides(&Caller::App(SESSION), &[SESSION]);
    hides(&Caller::Tv(TOKEN), &[TOKEN]);
    let code = display::Code {
        id: "tv".to_owned(),
        code: CODE.to_owned(),
        proof: PROOF.to_owned(),
        expires_at: 1,
    };
    hides(&code, &[CODE, PROOF]);
}

#[test]
fn printing_an_outside_sign_in_never_shows_a_secret() {
    let change = identity::Change {
        issuer: "https://id.example.test".to_owned(),
        client_id: "wordperch".to_owned(),
        client_secret: Some(KEY.to_owned()),
        name: "Home sign-in".to_owned(),
        role_claim: "groups".to_owned(),
        admin_groups: Vec::new(),
        reader_groups: Vec::new(),
    };
    hides(&change, &[KEY]);
    let authorization = Authorization {
        url: format!("https://id.example.test/?state={STATE}&nonce={NONCE}"),
        state: STATE.to_owned(),
        nonce: NONCE.to_owned(),
        code_verifier: VERIFIER.to_owned(),
    };
    hides(&authorization, &[STATE, NONCE, VERIFIER]);
    let started = Started {
        state: STATE,
        binding: BINDING,
        code_verifier: VERIFIER,
        nonce: NONCE,
        principal: Some("ada"),
    };
    hides(&started, &[STATE, BINDING, VERIFIER, NONCE]);
    let pending = Pending {
        code_verifier: VERIFIER.to_owned(),
        nonce: NONCE.to_owned(),
        principal: Some("ada".to_owned()),
    };
    hides(&pending, &[VERIFIER, NONCE]);
    let renewed = Refresh::Renewed {
        refresh_token: Some(TOKEN.to_owned()),
        claims: Some([("email".to_owned(), CLAIM.into())].into_iter().collect()),
    };
    hides(&renewed, &[TOKEN, CLAIM]);
    let identity = Identity {
        issuer: "https://id.example.test".to_owned(),
        subject: "ada".to_owned(),
        role: None,
        sid: None,
        refresh_token: Some(TOKEN.to_owned()),
        groups: Vec::new(),
    };
    let sign_in = SignIn {
        id: "sign-in",
        identity: &identity,
        role: "reader",
        principal: "ada",
        token: SESSION,
        sealed: None,
    };
    hides(&sign_in, &[SESSION, TOKEN]);
}

#[test]
fn printing_a_stored_or_new_key_never_shows_it() {
    let entry = Entry {
        slot: OPENROUTER,
        secret: KEY,
        label: None,
    };
    hides(&entry, &[KEY]);
    let swap = Swap {
        expected: KEY,
        secret: NEXT_KEY,
    };
    hides(&swap, &[KEY, NEXT_KEY]);
    let key = keys::Created {
        key: keys::Key {
            id: "key".to_owned(),
            label: "Shortcut".to_owned(),
            hint: "wp_1".to_owned(),
            scopes: Vec::new(),
            libraries: None,
            created_at: 1,
            expires_at: None,
            last_used_at: None,
            revoked_at: None,
            expired: false,
            uses: 0,
            recent: Vec::new(),
        },
        secret: KEY.to_owned(),
    };
    hides(&key, &[KEY]);
    let app = reading_apps::Created {
        password: reading_apps::Password {
            id: "app".to_owned(),
            label: "Tablet".to_owned(),
            login: "ada".to_owned(),
            created_at: 1,
            last_used_at: None,
            revoked_at: None,
            downloads: 0,
            recent: Vec::new(),
        },
        secret: PASSWORD.to_owned(),
    };
    hides(&app, &[PASSWORD]);
}
