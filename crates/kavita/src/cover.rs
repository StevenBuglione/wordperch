use reqwest::StatusCode;

use crate::catalog::id;
use crate::{Failure, Kavita};

pub const MAX_COVER: usize = 2 * 1024 * 1024;

pub const COVER_TYPES: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "image/gif"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

impl Kavita {
    pub async fn cover(&self, key: &str, series: &str, chapter: Option<&str>) -> Result<Cover, Failure> {
        let series = id(series)?;
        let chapter = chapter.map(id).transpose()?;
        let url = match chapter {
            Some(chapter) => format!("{}?chapterId={chapter}", self.endpoint("Image/chapter-cover")),
            None => format!("{}?seriesId={series}", self.endpoint("Image/series-cover")),
        };
        let unavailable = |_| Failure("upstream_unavailable");
        let mut response = self
            .http
            .get(url)
            .header("x-api-key", key)
            .send()
            .await
            .map_err(unavailable)?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED => return Err(Failure("upstream_key_rejected")),
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => return Err(Failure("upstream_not_found")),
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
