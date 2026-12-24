use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::source::Introduction;
use crate::{Installed, Sources, Subject};

fn asks(host: &str) -> Vec<String> {
    vec![format!("network:{host}")]
}

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn an_admins_order_comes_first_and_the_rest_follow_in_a_fixed_order<D: Db, T: Sources<D>>(
    db: &D::Conn,
) -> Result<(), String>
where
    D::Error: Debug,
{
    let ids = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
    let every = ids(&["c", "b", "a"]);
    let before = held("ordered", T::ordered(db, Subject::People, &every))?;
    assert_eq!(before, ids(&["a", "b", "c"]));
    held(
        "set_order",
        T::set_order(db, Subject::People, &ids(&["c", "gone", "b"])),
    )?;
    let after = held("ordered again", T::ordered(db, Subject::People, &every))?;
    assert_eq!(after, ids(&["c", "b", "a"]));
    let books = held("ordered books", T::ordered(db, Subject::Books, &every))?;
    assert_eq!(books, before);
    Ok(())
}

pub fn a_change_among_the_sources_is_noticed_once<D: Db, T: Sources<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    let one = |on| {
        [Installed {
            id: "a".to_owned(),
            name: "A source".to_owned(),
            on,
            asks: asks("a.test"),
        }]
    };
    held("agree", T::agree(db, "a", &asks("a.test")))?;
    for (installed, changed) in [(one(true), true), (one(true), false), (one(false), true)] {
        assert_eq!(held("installed", T::installed(db, &installed))?, changed);
    }
    assert!(held("removed", T::installed(db, &[]))?);
    assert!(!held("still removed", T::installed(db, &[]))?);
    Ok(())
}

pub fn nothing_is_allowed_before_an_admin_agrees_to_all_a_source_asks_for<D: Db, T: Sources<D>>(
    db: &D::Conn,
) -> Result<(), String>
where
    D::Error: Debug,
{
    let source = |hosts: &[&str]| Introduction {
        id: "a".to_owned(),
        asks: hosts.iter().flat_map(|host| asks(host)).collect(),
        ..Introduction::default()
    };
    let (small, large) = (source(&["a.test"]), source(&["a.test", "b.test"]));
    let place = |source: &Introduction| -> Result<Vec<String>, String> {
        let installed = Installed {
            id: source.id.clone(),
            name: "A source".to_owned(),
            on: true,
            asks: source.asks.clone(),
        };
        held("installed", T::installed(db, &[installed]))?;
        held("allowed", T::allowed(db, &[source]))
    };
    assert!(place(&small)?.is_empty(), "nobody agreed");
    held("agree at first", T::agree_at_first(db, "a", &small.asks))?;
    assert_eq!(place(&small)?, ["a"]);
    held("agree at first", T::agree_at_first(db, "a", &large.asks))?;
    assert!(
        held("allowed", T::allowed(db, &[&large]))?.is_empty(),
        "it asks for more"
    );
    assert!(place(&large)?.is_empty(), "it asks for more");
    held("agree to more", T::agree(db, "a", &large.asks))?;
    assert_eq!(place(&large)?, ["a"]);
    assert_eq!(place(&small)?, ["a"]);
    held("withdraw", T::withdraw(db, "a"))?;
    assert!(place(&small)?.is_empty(), "the admin took it back");
    held("agree again", T::agree(db, "a", &small.asks))?;
    held("removed", T::installed(db, &[]))?;
    assert!(place(&small)?.is_empty(), "a plugin that was removed starts over");
    Ok(())
}

#[macro_export]
macro_rules! sources_contract {
    ($db:ty, $sources:ty, $fresh:expr) => {
        #[test]
        fn nothing_is_allowed_before_an_admin_agrees_to_all_a_source_asks_for() {
            let db = $fresh;
            $crate::contract::nothing_is_allowed_before_an_admin_agrees_to_all_a_source_asks_for::<$db, $sources>(&db)
                .unwrap();
        }

        #[test]
        fn an_admins_order_comes_first_and_the_rest_follow_in_a_fixed_order() {
            let db = $fresh;
            $crate::contract::an_admins_order_comes_first_and_the_rest_follow_in_a_fixed_order::<$db, $sources>(&db)
                .unwrap();
        }

        #[test]
        fn a_change_among_the_sources_is_noticed_once() {
            let db = $fresh;
            $crate::contract::a_change_among_the_sources_is_noticed_once::<$db, $sources>(&db).unwrap();
        }
    };
}
