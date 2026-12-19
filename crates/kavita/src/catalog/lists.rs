use super::{Obj, ReadingList, ReadingListItem, id};
use crate::{Failure, Kavita, reply};

impl Kavita {
    pub async fn reading_lists(&self, key: &str) -> Result<Vec<ReadingList>, Failure> {
        let listed: Vec<Obj<ReadingList>> = reply(
            self.http
                .post(format!(
                    "{}?includePromoted=true&sortByLastModified=false",
                    self.endpoint("ReadingList/lists")
                ))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body("{}")
                .send()
                .await,
        )
        .await?;
        Ok(listed.into_iter().map(|Obj(l)| l).collect())
    }

    pub async fn reading_list_items(&self, key: &str, list: &str) -> Result<Vec<ReadingListItem>, Failure> {
        let list = id(list)?;
        let items: Vec<Obj<ReadingListItem>> = reply(
            self.http
                .get(format!("{}?readingListId={list}", self.endpoint("ReadingList/items")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(items.into_iter().map(|Obj(i)| i).collect())
    }

    pub async fn create_reading_list(&self, key: &str, title: &str) -> Result<ReadingList, Failure> {
        let body = serde_json::json!({ "title": title }).to_string();
        let Obj(list): Obj<ReadingList> = reply(
            self.http
                .post(self.endpoint("ReadingList/create"))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body)
                .send()
                .await,
        )
        .await?;
        Ok(list)
    }

    pub async fn add_to_reading_list(
        &self,
        key: &str,
        list: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> Result<(), Failure> {
        let (list, series) = (id(list)?, id(series)?);
        let (route, body) = match chapter.map(id).transpose()? {
            Some(chapter) => (
                "ReadingList/update-by-chapter",
                format!(r#"{{"readingListId":{list},"seriesId":{series},"chapterId":{chapter}}}"#),
            ),
            None => (
                "ReadingList/update-by-series",
                format!(r#"{{"readingListId":{list},"seriesId":{series}}}"#),
            ),
        };
        accepted(
            self.http
                .post(self.endpoint(route))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body)
                .send()
                .await,
        )
    }

    pub async fn remove_from_reading_list(&self, key: &str, list: &str, item: &str) -> Result<(), Failure> {
        let (list, item) = (id(list)?, id(item)?);
        accepted(
            self.http
                .post(self.endpoint("ReadingList/delete-item"))
                .header("x-api-key", key)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(format!(r#"{{"readingListId":{list},"readingListItemId":{item}}}"#))
                .send()
                .await,
        )
    }
}

fn accepted(sent: reqwest::Result<reqwest::Response>) -> Result<(), Failure> {
    let Ok(response) = sent else {
        return Err(Failure("upstream_unavailable"));
    };
    match response.status().as_u16() {
        200 | 204 => Ok(()),
        401 => Err(Failure("upstream_key_rejected")),
        403 => Err(Failure("upstream_access_denied")),
        404 => Err(Failure("upstream_not_found")),
        _ => Err(Failure("upstream_unavailable")),
    }
}
