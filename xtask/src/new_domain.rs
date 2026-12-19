use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, bail};

struct Names {
    kebab: String,
    snake: String,
    camel: String,
}

impl Names {
    fn of(name: &str) -> anyhow::Result<Self> {
        let valid = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !name.ends_with('-')
            && !name.contains("--")
            && !name.ends_with("-api");
        if !valid {
            bail!("a domain name is lowercase words joined by hyphens, without -api: {name}");
        }
        let camel = name
            .split('-')
            .map(|word| {
                let mut letters = word.chars();
                letters.next().map_or_else(String::new, |first| {
                    first.to_ascii_uppercase().to_string() + letters.as_str()
                })
            })
            .collect();
        Ok(Self {
            kebab: name.to_owned(),
            snake: name.replace('-', "_"),
            camel,
        })
    }

    fn fill(&self, template: &str) -> String {
        template
            .replace("{kebab}", &self.kebab)
            .replace("{snake}", &self.snake)
            .replace("{camel}", &self.camel)
    }
}

const API_MANIFEST: &str = r#"[package]
name = "wordperch-{kebab}-api"
description = "The {kebab} domain's contract: its types and the operations it offers."
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish = false

[package.metadata.wordperch]
layer = "api"

[lints]
workspace = true

[features]
contract = []

[dependencies]
wordperch-core = { path = "../core" }
workspace-hack = { version = "0.1", path = "../workspace-hack" }
"#;

const API_LIB: &str = r#"use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;

use wordperch_core::db::Db;

pub trait {camel}<D: Db> {
    fn ready(db: &D::Conn) -> Result<bool, D::Error>;
}
"#;

const API_CONTRACT: &str = r#"use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::{camel};

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn a_fresh_database_is_ready<D: Db, T: {camel}<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    assert!(held("ready", T::ready(db))?);
    Ok(())
}

#[macro_export]
macro_rules! {snake}_contract {
    ($db:ty, ${snake}:ty, $fresh:expr) => {
        #[test]
        fn a_fresh_database_is_ready() {
            let db = $fresh;
            $crate::contract::a_fresh_database_is_ready::<$db, ${snake}>(&db).unwrap();
        }
    };
}
"#;

const MANIFEST: &str = r#"[package]
name = "wordperch-{kebab}"
description = "The {kebab} domain."
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish = false

[package.metadata.wordperch]
layer = "domain"

[lints]
workspace = true

[dependencies]
rusqlite.workspace = true
wordperch-{kebab}-api = { path = "../{kebab}-api" }
wordperch-store = { path = "../store" }
workspace-hack = { version = "0.1", path = "../workspace-hack" }

[dev-dependencies]
wordperch-{kebab}-api = { path = "../{kebab}-api", features = ["contract"] }
"#;

const LIB: &str = r#"use workspace_hack as _;

use rusqlite::Connection;
use wordperch_store::Sqlite;

#[derive(Debug, Clone, Copy, Default)]
pub struct {camel};

impl wordperch_{snake}_api::{camel}<Sqlite> for {camel} {
    #[inline]
    fn ready(db: &Connection) -> rusqlite::Result<bool> {
        db.query_row("SELECT 1", [], |row| row.get::<_, i64>(0)).map(|one| one == 1)
    }
}
"#;

const CONTRACT_TEST: &str = r#"#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_{snake}::{camel};
use wordperch_{snake}_api::{snake}_contract;
use wordperch_store::{Sqlite, migrations};

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db
}

{snake}_contract!(Sqlite, {camel}, fresh());
"#;

pub(crate) fn run(name: &str) -> anyhow::Result<()> {
    let names = Names::of(name)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("the workspace root")?;
    let api = root.join("crates").join(format!("{}-api", names.kebab));
    let domain = root.join("crates").join(&names.kebab);
    if api.exists() || domain.exists() {
        bail!("crates/{0} or crates/{0}-api already exists", names.kebab);
    }
    let files = [
        (api.join("Cargo.toml"), API_MANIFEST),
        (api.join("src/lib.rs"), API_LIB),
        (api.join("src/contract.rs"), API_CONTRACT),
        (domain.join("Cargo.toml"), MANIFEST),
        (domain.join("src/lib.rs"), LIB),
        (domain.join("tests/contract.rs"), CONTRACT_TEST),
    ];
    for (path, template) in files {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, names.fill(template)).with_context(|| format!("writing {}", path.display()))?;
    }
    let formatted = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root)
        .args(["fmt", "-p"])
        .arg(format!("wordperch-{}", names.kebab))
        .arg("-p")
        .arg(format!("wordperch-{}-api", names.kebab))
        .status()
        .context("running cargo fmt")?;
    if !formatted.success() {
        bail!("cargo fmt failed on the new crates");
    }
    writeln!(
        std::io::stdout(),
        "new-domain: created crates/{0}-api and crates/{0}. Next:",
        names.kebab
    )?;
    writeln!(std::io::stdout(), "  tools/dev/cargo hakari generate")?;
    writeln!(
        std::io::stdout(),
        "  UPDATE_PUBLIC_API=1 tools/dev/cargo nextest run -p wordperch-architecture"
    )?;
    writeln!(
        std::io::stdout(),
        "  tools/dev/cargo nextest run -p wordperch-{}",
        names.kebab
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Names;

    #[test]
    fn names_follow_the_crate_conventions() {
        let names = Names::of("reading-goals").unwrap();
        assert_eq!(
            (names.kebab.as_str(), names.snake.as_str(), names.camel.as_str()),
            ("reading-goals", "reading_goals", "ReadingGoals")
        );
        assert_eq!(
            names.fill("wordperch_{snake}::{camel}"),
            "wordperch_reading_goals::ReadingGoals"
        );
    }

    #[test]
    fn a_name_that_cannot_be_a_crate_is_refused() {
        for name in ["", "Goals", "goals-", "two--words", "goals-api", "9lives", "goals_x"] {
            assert!(Names::of(name).is_err(), "{name}");
        }
    }
}
