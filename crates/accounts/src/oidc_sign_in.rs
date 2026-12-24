mod service;

use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::{verifier, verifier_matches};
use wordperch_store::CachedReads as _;

use crate::{Result, reader, token_shaped};
pub use wordperch_accounts_api::oidc_sign_in::{PENDING_SECONDS, Pending, Started};

pub fn start(
    db: &Transaction<'_>,
    Started {
        state,
        binding,
        code_verifier,
        nonce,
        principal,
    }: Started<'_>,
    now: i64,
) -> Result<()> {
    db.execute("DELETE FROM oidc_pending WHERE expires_at<=?", [now])?;
    db.execute(
        "INSERT INTO oidc_pending VALUES(?,?,?,?,?,?)",
        params![
            verifier(state).as_slice(),
            verifier(binding).as_slice(),
            code_verifier,
            nonce,
            principal,
            now + PENDING_SECONDS
        ],
    )?;
    Ok(())
}

pub fn take(db: &Transaction<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>> {
    let row = db
        .query_row_cached(
            "DELETE FROM oidc_pending WHERE state_verifier=? RETURNING binding_verifier,code_verifier,nonce,principal_id,expires_at",
            [verifier(state).as_slice()],
            |row| {
                Ok((
                    reader::column_bytes(row.get_ref(0)?),
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((stored, code_verifier, nonce, principal, expires)) = row else {
        return Ok(None);
    };
    let bound = binding.is_some_and(|b| token_shaped(b) && verifier_matches(b, &stored));
    Ok((expires > now && bound).then_some(Pending {
        code_verifier,
        nonce,
        principal,
    }))
}
