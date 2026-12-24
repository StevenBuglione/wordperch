use std::sync::atomic::{AtomicBool, Ordering};

use wordperch_core::utf16;

use super::answer::limit_remaining;
use super::{KEYS_PAGE, OpenRouter, Refusal, Secret, patterns};
use crate::providers::{AccountStatus, BoxFuture, Failure, Problem, SignIn};

pub(super) struct KeySignIn {
    pub(super) router: OpenRouter,
    pub(super) reader: String,
    pub(super) used: AtomicBool,
}

impl std::fmt::Debug for KeySignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignIn(redacted)")
    }
}

pub(super) fn describe(key: &str) -> String {
    let lines = utf16::lines(key).len();
    if lines > 1 {
        format!("the key spans {lines} lines")
    } else if !key.starts_with("sk-or-") {
        "an OpenRouter key starts with sk-or-".to_owned()
    } else {
        format!("the key has {} characters", utf16::utf16_len(key))
    }
}

impl SignIn for KeySignIn {
    fn authorize_url(&self) -> &str {
        KEYS_PAGE
    }

    fn domain(&self) -> &'static str {
        "openrouter.ai"
    }

    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        let key = utf16::trim(pasted);
        if !patterns::KEY.is_match(key) {
            return Err(Failure::with(Problem::SignInCodeFormat, describe(key)));
        }
        Ok(key.to_owned())
    }

    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            let code = Secret::new(code);
            if !patterns::KEY.is_match(code.reveal()) || self.used.swap(true, Ordering::SeqCst) {
                return Err(Failure::with(
                    Problem::SignInFailed,
                    "the key was already submitted or is misshapen",
                ));
            }
            let record = match self.router.key_record(&code).await {
                Ok(record) => record,
                Err(Refusal::Key) => {
                    return Err(Failure::with(Problem::SignInFailed, "OpenRouter refused the key"));
                }
                Err(Refusal::Other(failure)) => return Err(failure),
            };
            limit_remaining(&record)?;
            let (reader, key) = (self.reader.clone(), code.clone());
            self.router.vault(move |keys| keys.link(&reader, key.reveal())).await?;
            Ok(AccountStatus::Connected)
        })
    }

    fn cancel(&self) {
        self.used.store(true, Ordering::SeqCst);
    }
}

pub(super) fn connection(reader: &str) -> Result<(), Failure> {
    if crate::providers::valid_reader(reader) {
        Ok(())
    } else {
        Err(Failure::with(Problem::Failed, "Failed requirement."))
    }
}
