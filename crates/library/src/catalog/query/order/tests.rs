use rusqlite::{Connection, StatementStatus, params_from_iter};
use wordperch_library_api::catalog::query::{Query, Scope, View};
use wordperch_store::migrations;

use super::super::{Added, page_of, view_condition};
use super::order_of;

fn stocked(books: i64) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    wordperch_store::filing::register(&db).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(&format!(
        "PRAGMA foreign_keys=OFF;
         CREATE TEMP TABLE n AS WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM c WHERE i<{books}) SELECT i FROM c;
         INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,seen) SELECT 'kavita',i,'1','S','s','','',1 FROM n;
         INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,book_id,copy_id,title,sort_title,added_at,position)
             SELECT 'kavita',i,i,'b'||i,'k'||i,'Lamp '||i,'lamp '||i,'',0 FROM n;
         INSERT INTO catalog_writer(connection_id,upstream_series,upstream_chapter,person_id,name,position)
             SELECT 'kavita',i,i,'p'||i,'Mara Ellison '||i,0 FROM n;"
    ))
    .unwrap();
    db
}

fn steps(db: &Connection, sort: &str) -> i32 {
    let view = View {
        sources: vec![Scope {
            connection: "kavita".into(),
            sections: vec!["1".into()],
            age: None,
            listed: None,
        }],
        by_key: false,
    };
    let query = Query {
        sort: sort.into(),
        limit: 30,
        ..Query::default()
    };
    let condition = view_condition(&view, &query, &Added::default()).unwrap();
    let page = page_of(&order_of(&query, None), &condition, &query);
    let mut statement = db.prepare(&page.text).unwrap();
    let mut rows = statement.query(params_from_iter(&page.args)).unwrap();
    let mut found = 0;
    while rows.next().unwrap().is_some() {
        found += 1;
    }
    drop(rows);
    assert_eq!(found, 30);
    statement.get_status(StatementStatus::VmStep)
}

fn told_everything(db: &Connection) {
    db.execute_batch(
        "INSERT INTO person_detail(connection_id,person_id,field,origin,outcome,text,checked_at)
         SELECT 'kavita','p'||i,'sort_name','library','value','Ellison, Mara '||i,1 FROM n",
    )
    .unwrap();
}

#[test]
fn twice_the_books_take_about_twice_the_work_with_a_sort_name_for_every_author() {
    let (few, many) = (stocked(400), stocked(800));
    for db in [&few, &many] {
        told_everything(db);
    }
    for sort in ["title", "author"] {
        let (less, more) = (steps(&few, sort), steps(&many, sort));
        println!("{sort}: {less} steps for 400 books, {more} for 800");
        assert!(
            2 * more < 5 * less,
            "{sort}: {less} steps for 400 books, {more} for 800"
        );
    }
}
