use std::time::Duration;

use serde::Deserialize;

use crate::bundle::sha256;

const CONNECT: Duration = Duration::from_secs(2);
const ANSWER: Duration = Duration::from_secs(10);
const LARGEST: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub base: String,
    pub version: String,
    pub build: u32,
    pub page: Option<(String, String)>,
}

#[derive(Deserialize)]
struct Answered {
    version: String,
    build: i64,
}

pub(crate) fn check(expected: &Expected) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(ask(expected))
}

async fn ask(expected: &Expected) -> Result<(), String> {
    let client = wordperch_net::client(CONNECT, ANSWER).ok_or("the readiness check couldn't be set up")?;
    let get = async |path: &str| -> Result<Vec<u8>, String> {
        let mut answer = client
            .get(format!("{}{path}", expected.base))
            .send()
            .await
            .map_err(|_| "it doesn't answer yet".to_owned())?;
        if !answer.status().is_success() {
            return Err(format!("{path} answers {}", answer.status().as_u16()));
        }
        let mut body = Vec::new();
        while let Some(part) = answer
            .chunk()
            .await
            .map_err(|_| "its answer stopped early".to_owned())?
        {
            body.extend_from_slice(&part);
            if body.len() > LARGEST {
                return Err(format!("{path} is too large"));
            }
        }
        Ok(body)
    };
    get("/health/ready").await?;
    let release: Answered =
        serde_json::from_slice(&get("/api/v2/release").await?).map_err(|_| "it doesn't say its version".to_owned())?;
    if release.version != expected.version || release.build != i64::from(expected.build) {
        return Err(format!(
            "WordPerch {} build {} answers instead",
            release.version, release.build
        ));
    }
    if let Some((name, digest)) = &expected.page
        && sha256(&get(&format!("/reader/{name}")).await?) != *digest
    {
        return Err("its web reader isn't the one from this version".to_owned());
    }
    Ok(())
}
