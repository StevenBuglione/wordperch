use crate::watched::Watched as _;
use reqwest::StatusCode;

use crate::catalog::id;
use crate::{Failure, Kavita};
pub use wordperch_kavita_api::cover::{COVER_TYPES, Cover, MAX_COVER};

impl Kavita {
    pub async fn cover(&self, key: &str, series: &str, chapter: Option<&str>) -> Result<Cover, Failure> {
        let series = id(series)?;
        let chapter = chapter.map(id).transpose()?;
        let url = match chapter {
            Some(chapter) => format!("{}?chapterId={chapter}", self.endpoint("Image/chapter-cover")),
            None => format!("{}?seriesId={series}", self.endpoint("Image/series-cover")),
        };
        self.picture(key, url).await
    }

    pub async fn portrait(&self, key: &str, person: &str) -> Result<Cover, Failure> {
        let person = id(person)?;
        self.picture(
            key,
            format!("{}?personId={person}", self.endpoint("Image/person-cover")),
        )
        .await
    }

    async fn picture(&self, key: &str, url: String) -> Result<Cover, Failure> {
        let unavailable = |_| Failure("upstream_unavailable");
        let mut response = self
            .http
            .get(url)
            .header("x-api-key", key)
            .asked("cover")
            .await
            .map_err(unavailable)?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED => return Err(Failure("upstream_key_rejected")),
            StatusCode::BAD_REQUEST | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
                return Err(Failure("upstream_not_found"));
            }
            _ => return Err(Failure("upstream_unavailable")),
        }
        let named = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .map(|v| v.as_bytes().split(|&b| b == b';').next().unwrap_or_default().to_vec());
        let content_type = named
            .and_then(|t| COVER_TYPES.into_iter().find(|known| known.as_bytes() == t.as_slice()))
            .ok_or(Failure("upstream_not_found"))?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MAX_COVER {
                return Err(Failure("upstream_not_found"));
            }
        }
        if bytes.is_empty() {
            return Err(Failure("upstream_not_found"));
        }
        Ok(Cover { content_type, bytes })
    }
}
