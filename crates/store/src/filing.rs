use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use rusqlite::Connection;
use rusqlite::functions::{Context, FunctionFlags};
use wordperch_core::names::{Filed, filed, filed_as, filed_title, fold};

type Way = fn(&str) -> Filed;

const PEOPLE_REMEMBERED: usize = 20_000;

pub fn register(db: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_INNOCUOUS;
    let ways: [(&str, Way); 2] = [("filed", |name| filed_as(fold(name))), ("filed_title", filed_title)];
    for (name, way) in ways {
        db.create_scalar_function(name, 1, flags, move |given: &mut Context<'_>| {
            let name = given.get_raw(0).as_str_or_null()?;
            Ok(name.map(|name| way(name).sortable()))
        })?;
    }
    let remembered: RefCell<HashMap<String, Arc<str>>> = RefCell::default();
    db.create_scalar_function("filed_person", 1, flags, move |given: &mut Context<'_>| {
        let Some(name) = given.get_raw(0).as_str_or_null()? else {
            return Ok(None);
        };
        let mut remembered = remembered.borrow_mut();
        if let Some(key) = remembered.get(name) {
            return Ok(Some(Arc::clone(key)));
        }
        if remembered.len() >= PEOPLE_REMEMBERED {
            remembered.clear();
        }
        let key: Arc<str> = filed(name).sortable().into();
        remembered.insert(name.to_owned(), Arc::clone(&key));
        Ok(Some(key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_ordered_the_way_a_reader_looks_for_a_name() {
        let db = Connection::open_in_memory().unwrap();
        register(&db).unwrap();
        db.execute_batch(
            "CREATE TABLE t(name TEXT);
             INSERT INTO t VALUES ('Zoe Adler'),('Élodie Émile'),('Owen Eck'),('Ann Zorn'),(NULL),('The Émile');",
        )
        .unwrap();
        let ordered = |by: &str| -> Vec<Option<String>> {
            db.prepare(&format!("SELECT name FROM t ORDER BY {by}(name), name"))
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        let named = |names: [&str; 5]| -> Vec<Option<String>> {
            std::iter::once(None)
                .chain(names.map(|name| Some(name.to_owned())))
                .collect()
        };
        assert_eq!(
            ordered("filed"),
            named(["Ann Zorn", "Élodie Émile", "Owen Eck", "The Émile", "Zoe Adler"])
        );
        assert_eq!(
            ordered("filed_title"),
            named(["Ann Zorn", "Élodie Émile", "The Émile", "Owen Eck", "Zoe Adler"])
        );
        assert_eq!(
            ordered("filed_person"),
            named(["Zoe Adler", "Owen Eck", "Élodie Émile", "The Émile", "Ann Zorn"])
        );
    }
}
