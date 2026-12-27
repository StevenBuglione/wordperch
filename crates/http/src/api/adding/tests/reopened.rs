use super::*;

const BLOCKS: &str = "SELECT coalesce(group_concat(id||href||start_utf16||'-'||end_utf16||sha256),'') FROM reading_block WHERE edition_id=?";

fn blocks(home: &Home, edition: &str) -> String {
    home.house.db.query_row(BLOCKS, [edition], |row| row.get(0)).unwrap()
}

#[tokio::test]
async fn a_book_whose_blocks_are_missing_opens_again_with_the_same_place() {
    let mut home = Home::new().await;
    let item = home
        .add(
            &home.ada,
            "one.epub",
            &volume("The Lantern Road", "Mara Ellison", None, ""),
        )
        .await;
    let book = text(&item["book"], "id").to_owned();
    let edition = home.opens(&home.ada, &book).await;
    let manifest = format!("editions/{edition}/manifest");
    let whole = home.get(&home.ada, &manifest).await;
    let before = blocks(&home, &edition);
    assert_ne!(before, "");
    home.house
        .db
        .execute("DELETE FROM reading_block WHERE edition_id=?", [&edition])
        .unwrap();
    assert_eq!(home.ask(&home.ada, "GET", &manifest, Value::Null).await.status, 409);
    home.restarts();

    assert_eq!(home.opens(&home.ada, &book).await, edition);
    assert_eq!(blocks(&home, &edition), before);
    assert_eq!(home.get(&home.ada, &manifest).await, whole);
}
