use crate::{
    Failure, ListItem, ReadingList,
    catalog::{Obj, id},
    service::{get, send},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: i32,
    #[serde(default)]
    title: String,
    #[serde(default)]
    item_count: i32,
    #[serde(default)]
    promoted: bool,
    owner_user_name: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: i32,
    #[serde(default)]
    order: i32,
    chapter_id: i32,
    series_id: i32,
}
fn list(Obj(row): Obj<Row>) -> ReadingList {
    ReadingList {
        id: row.id.to_string(),
        title: row.title,
        item_count: row.item_count,
        promoted: row.promoted,
        owner: row.owner_user_name,
    }
}
pub(crate) fn all() -> Result<Vec<ReadingList>, Failure> {
    let rows: Vec<Obj<Row>> = send(
        "lookup",
        "ReadingList/lists?includePromoted=true&sortByLastModified=false",
        Some(json!({})),
    )?;
    Ok(rows.into_iter().map(list).collect())
}
pub(crate) fn items(key: &str) -> Result<Vec<ListItem>, Failure> {
    let rows: Vec<Obj<Item>> = get(&format!("ReadingList/items?readingListId={}", id(key)?))?;
    Ok(rows
        .into_iter()
        .map(|Obj(i)| ListItem {
            id: i.id.to_string(),
            order: i.order,
            series: i.series_id.to_string(),
            book: i.chapter_id.to_string(),
        })
        .collect())
}
pub(crate) fn create(title: &str) -> Result<ReadingList, Failure> {
    send("post", "ReadingList/create", Some(json!({"title":title}))).map(list)
}
pub(crate) fn add(key: &str, series: &str, chapter: Option<&str>) -> Result<(), Failure> {
    let (key, series) = (id(key)?, id(series)?);
    let (dest, body) = match chapter.map(id).transpose()? {
        Some(chapter) => (
            "ReadingList/update-by-chapter",
            json!({"readingListId":key,"seriesId":series,"chapterId":chapter}),
        ),
        None => (
            "ReadingList/update-by-series",
            json!({"readingListId":key,"seriesId":series}),
        ),
    };
    send::<Value>("post", dest, Some(body)).map(drop)
}
pub(crate) fn remove(key: &str, item: &str) -> Result<(), Failure> {
    send::<Value>(
        "post",
        "ReadingList/delete-item",
        Some(json!({"readingListId":id(key)?,"readingListItemId":id(item)?})),
    )
    .map(drop)
}
