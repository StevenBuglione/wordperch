use std::path::Path;

use rusqlite::Connection;

use super::{passwords, withdrawn};
use crate::snapshot::{SnapshotError, open_immutable};
use crate::store::DATABASE_FILE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Foreseen {
    pub passwords: Option<Vec<String>>,
    pub passkeys: Option<Vec<String>>,
}

pub fn foreseen(current: &Connection, backup: &Path) -> Result<Foreseen, SnapshotError> {
    let then = open_immutable(&backup.join(DATABASE_FILE))?;
    Ok(compared(current, &then, &withdrawn::known(current)))
}

pub(super) fn compared(current: &Connection, then: &Connection, withdrawn: &withdrawn::Withdrawn) -> Foreseen {
    Foreseen {
        passwords: passwords::differing(current, then).ok(),
        passkeys: withdrawn.passkey_holders(then).ok().flatten(),
    }
}
