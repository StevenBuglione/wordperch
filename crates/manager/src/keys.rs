use std::path::Path;

use wordperch_artifacts::signing::{self, Keys};
use wordperch_manager_api::{Code, Problem};

const LARGEST: u64 = 4096;

pub fn read_key(file: &Path) -> Result<String, Problem> {
    let refused = |why: &str| {
        Problem::new(
            Code::KeyUnreadable,
            format!("The key at {} can't be used: {why}.", file.display()),
        )
    };
    let found = std::fs::metadata(file).map_err(|error| refused(&error.to_string()))?;
    if found.len() > LARGEST {
        return Err(refused("it is too large"));
    }
    let text = std::fs::read_to_string(file).map_err(|error| refused(&error.to_string()))?;
    if text.contains("PRIVATE KEY") {
        return Err(refused("it is a private key, and only the public one belongs here"));
    }
    signing::decode_key(&text)
        .map(|_| text.trim().to_owned())
        .ok_or_else(|| refused("it isn't a P-256 public key"))
}

pub(crate) fn trusted(own: Option<&str>) -> Keys {
    let mut keys = signing::wordperch_keys();
    if let Some(key) = own.and_then(signing::decode_key) {
        keys.insert(signing::key_id(&key), key.to_vec());
    }
    keys
}
