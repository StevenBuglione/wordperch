use rusqlite::Connection;
use rusqlite::functions::{Context, FunctionFlags};
use wordperch_core::names::{Filed, filed_as, filed_title, fold};

type Way = fn(&str) -> Filed;

pub fn register(db: &Connection) -> rusqlite::Result<()> {
    let ways: [(&str, Way); 3] = [
        ("filed", |name| filed_as(fold(name))),
        ("filed_title", filed_title),
        ("filed_person", wordperch_core::names::filed),
    ];
    for (name, way) in ways {
        db.create_scalar_function(
            name,
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_INNOCUOUS,
            move |given: &mut Context<'_>| {
                let name: Option<String> = given.get(0)?;
                Ok(name.map(|name| way(&name).sortable()))
            },
        )?;
    }
    Ok(())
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
