use argon2::password_hash::{PasswordHash, PasswordHasher as _, PasswordVerifier as _, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};

fn engine() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::DEFAULT)
}

pub fn encode(password: &str) -> Option<String> {
    let mut bytes = [0; 16];
    crate::random(&mut bytes).ok()?;
    let salt = SaltString::encode_b64(&bytes).ok()?;
    Some(engine().hash_password(password.as_bytes(), &salt).ok()?.to_string())
}

pub fn matches(password: &str, encoded: Option<&str>) -> bool {
    if let Some(hash) = encoded.and_then(|value| PasswordHash::new(value).ok()) {
        return engine().verify_password(password.as_bytes(), &hash).is_ok();
    }
    drop(encode(password));
    false
}
