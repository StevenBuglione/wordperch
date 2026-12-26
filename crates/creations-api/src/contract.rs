use std::collections::BTreeMap;

use crate::run::Language;
use crate::{Creations, Need};

const SMALL: &str = r#"{
  "format": 1,
  "name": "On my shelf",
  "icon": "books",
  "shows": [{
    "at": "home",
    "look": [{ "as": "all", "from": "books" }],
    "parts": [{ "covers": { "books": "all" } }]
  }]
}"#;

pub fn a_small_one_is_read<T: Creations>() -> Result<(), String> {
    let creation = T::read(SMALL).map_err(|problems| format!("{problems:?}"))?;
    assert_eq!(creation.name, "On my shelf");
    assert_eq!(T::needs(&creation), [Need::Books]);
    assert_eq!(T::plain(&creation, &BTreeMap::new(), Language::English).shows.len(), 1);
    Ok(())
}

pub fn anything_unknown_is_refused<T: Creations>() {
    for (from, to) in [
        ("\"icon\"", "\"code\": \"1 + 1\", \"icon\""),
        ("\"from\": \"books\"", "\"from\": \"everybody\""),
        ("\"format\": 1", "\"format\": 2"),
        ("{ \"covers\": { \"books\": \"all\" } }", "{ \"html\": \"<b>\" }"),
    ] {
        assert!(T::read(&SMALL.replace(from, to)).is_err(), "{to} was read");
    }
}

#[macro_export]
macro_rules! creations_contract {
    ($creations:ty) => {
        #[test]
        fn a_small_one_is_read() {
            $crate::contract::a_small_one_is_read::<$creations>().unwrap();
        }

        #[test]
        fn anything_unknown_is_refused() {
            $crate::contract::anything_unknown_is_refused::<$creations>();
        }
    };
}
