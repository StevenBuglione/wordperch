use serde::{Deserialize, Serialize};

pub const FOLDER: &str = "wordperch-backups/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StorageSigning {
    S3,
    Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupStorageSpec {
    pub signs: StorageSigning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Store,
    Begin,
    Add,
    Finish,
    GiveUp,
    Unfinished,
    Read,
    List,
    Delete,
}

impl Turn {
    const fn methods(self) -> &'static [&'static str] {
        match self {
            Self::Store | Self::Begin | Self::Add | Self::Finish => &["PUT", "POST", "HEAD"],
            Self::GiveUp | Self::Delete => &["DELETE", "HEAD"],
            Self::Read => &["GET", "HEAD"],
            Self::Unfinished | Self::List => &["GET"],
        }
    }

    pub fn allows(self, about: &str, method: &str, name: &str) -> Result<(), &'static str> {
        let whole = matches!(self, Self::Unfinished | Self::List);
        let right = if whole { name.is_empty() } else { name == about };
        if !about.starts_with(FOLDER) || !right {
            return Err("A storage plugin may only touch the file WordPerch asked about.");
        }
        if !self.methods().contains(&method) {
            return Err("That method doesn't belong to what WordPerch asked for.");
        }
        Ok(())
    }
}
