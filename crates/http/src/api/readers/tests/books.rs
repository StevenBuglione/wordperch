use serde_json::Value;

use crate::api::signed_in::tests::House;

const SYNCED: &str = "
INSERT INTO library_connection(id, base_url) VALUES('kavita', 'http://kavita.test');
INSERT INTO library_active_source(singleton, connection_id) VALUES(1, 'kavita');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
    VALUES('ada', 'kavita', 1, 'Ada', x'01', 1);
INSERT INTO server_setting(name, value) VALUES('catalog_total', '40');
INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen)
    VALUES('kavita', 1, 1, 'Dune', 'dune', '2024', '2024', 1);
INSERT INTO catalog_sync(principal_id, connection_id, started_at) VALUES('ada', 'kavita', 1);
";

fn add(house: &House, chapter: i64) {
    let id = format!("book-{chapter}");
    house
        .db
        .execute("INSERT INTO library_series(id) VALUES(?)", [&id])
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
             VALUES(?1, ?1, 'kavita', '1', ?2, 'origin', 1)",
            (&id, chapter.to_string()),
        )
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, book_id, copy_id, position, title, sort_title, added_at)
             VALUES('kavita', '1', ?2, ?1, ?1, ?3, 'Dune', 'dune', '2024')",
            (&id, chapter.to_string(), chapter),
        )
        .unwrap();
}

async fn told(house: &House) -> (Option<i64>, Option<i64>) {
    let overview = house.call("GET", "admin/overview", &house.owner, Value::Null).await;
    assert_eq!(overview.status, 200, "{}", overview.body);
    let page = house.call("GET", "admin/libraries", &house.owner, Value::Null).await;
    assert_eq!(page.status, 200, "{}", page.body);
    (
        overview.body["books"].as_i64(),
        page.body["libraries"][0]["books"].as_i64(),
    )
}

#[tokio::test]
async fn server_details_and_libraries_give_the_same_number_of_books() {
    let house = House::new();
    house.db.execute_batch(SYNCED).unwrap();
    add(&house, 1);
    add(&house, 2);
    assert_eq!(told(&house).await, (None, None));
    house.db.execute("UPDATE catalog_sync SET finished_at=2", []).unwrap();
    assert_eq!(told(&house).await, (Some(2), Some(2)));
    add(&house, 3);
    assert_eq!(told(&house).await, (Some(3), Some(3)));
}
