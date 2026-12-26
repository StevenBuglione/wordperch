#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use std::collections::BTreeMap;

use rusqlite::Connection;
use wordperch_creations_api::format::Place;
use wordperch_creations_api::library::{Assistant, Library, Value};
use wordperch_creations_api::run::{Around, Asked, Before, Change, Kept, Language, Plain, Ran, Shown, Stopped, Turn};
use wordperch_creations_api::{Creation, Creations, Need, Problem};
use wordperch_helpers::Helpers;
use wordperch_helpers_api::helpers_contract;
use wordperch_store::{Sqlite, migrations};
use workspace_hack as _;

#[derive(Debug)]
struct NameOnly;

impl Creations for NameOnly {
    fn read(text: &str) -> Result<Creation, Vec<Problem>> {
        let file: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        let named = |field: &str| file.get(field).and_then(serde_json::Value::as_str).map(str::to_owned);
        let (Some(name), Some(icon)) = (named("name"), named("icon")) else {
            return Err(Vec::new());
        };
        Ok(Creation {
            name,
            icon,
            choices: Vec::new(),
            lists: Vec::new(),
            rules: Vec::new(),
            shows: Vec::new(),
        })
    }

    fn needs(_: &Creation) -> Vec<Need> {
        Vec::new()
    }

    fn plain(_: &Creation, _: &BTreeMap<String, String>, _: Language) -> Plain {
        Plain::default()
    }

    fn around(_: Around<'_>, _: Language) -> String {
        String::new()
    }

    fn starts(_: &Creation) -> BTreeMap<String, Value> {
        BTreeMap::new()
    }

    fn chosen_words(_: &Creation, _: &BTreeMap<String, Value>, _: &[String], _: Language) -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    fn turn(_: &str, _: &BTreeMap<String, Value>, _: &str, _: Language) -> Option<Turn> {
        None
    }

    fn turned(file: &str, _: &mut BTreeMap<String, Value>, _: &str, _: &str) -> Result<String, Problem> {
        Ok(file.to_owned())
    }

    fn run<L: Library, A: Assistant>(
        _: &Creation,
        rule: &str,
        _: &Asked<'_>,
        _: &L,
        _: Option<&A>,
    ) -> Result<Ran, Stopped> {
        Err(Stopped::NoSuchPart(rule.to_owned()))
    }

    fn keep(_: &Creation, _: &mut Kept, _: &[Change]) -> Before {
        Before::default()
    }

    fn undo(_: &mut Kept, _: Before) -> Vec<String> {
        Vec::new()
    }

    fn show<L: Library>(_: &Creation, _: Place, _: &Asked<'_>, _: &L) -> Result<Vec<Shown>, Stopped> {
        Ok(Vec::new())
    }
}

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(
        "PRAGMA foreign_keys=ON;
         INSERT INTO library_connection(id, base_url) VALUES('c1', 'https://library.invalid');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
            ('bob', 'c1', 2, 'Bob', x'01', 1), ('carol', 'c1', 3, 'Carol', x'01', 1);",
    )
    .unwrap();
    db
}

helpers_contract!(Sqlite, Helpers<NameOnly>, fresh(), "carol", "bob");
