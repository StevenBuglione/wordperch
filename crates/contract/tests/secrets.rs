use std::fmt::Debug;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use wordperch_contract::types;

const SECRET: &str = "made-up-secret";

#[derive(Default)]
struct Leaks(Vec<String>);

impl Leaks {
    fn look<T: Debug + DeserializeOwned>(&mut self, sent: Value) {
        let name = std::any::type_name::<T>();
        assert!(sent.to_string().contains(SECRET), "{name} was built without a secret");
        match serde_json::from_value::<T>(sent) {
            Ok(read) => {
                let printed = format!("{read:?} {read:#?}");
                if printed.contains(SECRET) {
                    self.0.push(name.to_owned());
                }
            }
            Err(e) => self.0.push(format!("{name} could not be built: {e}")),
        }
    }
}

#[test]
fn printing_what_an_owner_sends_or_is_given_never_shows_a_secret() {
    let mut leaks = Leaks::default();
    let storage = json!({"address": "https://s3.test", "bucket": "b", "keyId": "id", "secret": SECRET});
    leaks.look::<types::BackupStorageChange>(storage);
    leaks.look::<types::BackupStorageSaved>(json!({
        "recoveryKey": SECRET,
        "backups": {"backups": [], "nightly": true},
    }));
    leaks.look::<types::BackupCopySearch>(json!({"recoveryKey": SECRET}));
    leaks.look::<types::BackupCopyRestore>(json!({"recoveryKey": SECRET, "copy": "one"}));
    leaks.look::<types::LibraryConfiguration>(json!({"origin": "https://books.test", "authKey": SECRET}));
    leaks.look::<types::NewLibrary>(json!({
        "provider": "kavita",
        "name": "Books",
        "location": "https://books.test",
        "credential": SECRET,
    }));
    leaks.look::<types::SourceReplacementInput>(json!({"reviewId": "one", "authKey": SECRET}));
    leaks.look::<types::ApiKeyCreated>(json!({
        "key": {"id": "one", "label": "Script", "hint": "abcd", "scopes": [], "createdAt": 1},
        "secret": SECRET,
    }));
    leaks.look::<types::IdentitySetupChange>(json!({
        "issuer": "https://sign-in.test",
        "clientId": "wordperch",
        "clientSecret": SECRET,
        "name": "Sign-in",
    }));
    leaks.look::<types::ReaderInvitation>(json!({"code": SECRET, "expiresAt": 1}));
    leaks.look::<types::ClaimRequest>(json!({"code": SECRET, "name": "Owner"}));
    leaks.look::<types::SpeechServiceChange>(json!({"address": "https://voice.test", "key": SECRET}));
    leaks.look::<types::VoiceServiceChange>(json!({"address": "https://voice.test", "key": SECRET}));
    leaks.look::<types::AgentApproval>(json!({"code": SECRET, "expiresInDays": 7}));
    leaks.look::<types::AgentCode>(json!({"code": SECRET}));
    leaks.look::<types::AgentExchange>(json!({"proof": SECRET}));
    leaks.look::<types::AgentOffer>(json!({"id": "one", "code": SECRET, "proof": SECRET, "expiresAt": 1}));
    leaks.look::<types::ServerAddress>(json!({
        "available": true,
        "phase": "signIn",
        "percent": 10,
        "link": "https://sign-in.test/a/made-up-secret",
        "endsSoon": false,
    }));
    assert_eq!(leaks.0, Vec::<String>::new());
}

#[test]
fn printing_what_a_reader_sends_or_is_given_never_shows_a_secret() {
    let mut leaks = Leaks::default();
    leaks.look::<types::CredentialInput>(json!({"secret": SECRET}));
    leaks.look::<types::ReadingAppCreated>(json!({
        "password": {"id": "one", "label": "Phone", "login": "reader", "createdAt": 1},
        "secret": SECRET,
    }));
    leaks.look::<types::AgentTokenCreated>(json!({
        "token": {"id": "one", "label": "Agent", "hint": "abcd", "allowChanges": false, "createdAt": 1},
        "secret": SECRET,
    }));
    leaks.look::<types::AutomationCreated>(json!({
        "automation": {
            "id": "one",
            "target": "webhook",
            "label": "Hook",
            "events": ["book.finished"],
            "paused": false,
            "createdAt": 1,
        },
        "secret": SECRET,
    }));
    leaks.look::<types::AutomationInput>(json!({
        "target": "readwise",
        "label": "Readwise",
        "events": ["highlight.created"],
        "token": SECRET,
    }));
    leaks.look::<types::PushDeviceInput>(json!({
        "name": "Phone",
        "transport": "webpush",
        "endpoint": "https://push.test/made-up-secret",
        "p256dh": "made-up-secret",
        "auth": SECRET,
    }));
    leaks.look::<types::AiCode>(json!({"code": SECRET}));
    leaks.look::<types::AiHandoff>(json!({"reference": SECRET, "expiresAt": 1}));
    leaks.look::<types::AiHandoffRedeem>(json!({"reference": SECRET}));
    leaks.look::<types::AiSignInStarted>(json!({
        "flow": "one",
        "authorizeUrl": "https://sign-in.test/?state=made-up-secret",
        "domain": "sign-in.test",
        "expiresAt": 1,
        "userCode": SECRET,
    }));
    leaks.look::<types::CheckpointRecoveryCode>(json!({"code": SECRET, "expiresAt": 1}));
    leaks.look::<types::CheckpointRecoveryInput>(json!({"code": SECRET}));
    leaks.look::<types::DisplayApproval>(json!({"code": SECRET}));
    leaks.look::<types::DisplayCode>(json!({"id": "one", "code": SECRET, "proof": SECRET, "expiresAt": 1}));
    leaks.look::<types::DisplayExchange>(json!({"proof": SECRET}));
    assert_eq!(leaks.0, Vec::<String>::new());
}
