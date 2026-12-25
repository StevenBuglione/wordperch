use std::time::Duration;

use reqwest::Method;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, ORIGIN};
use serde_json::Value;
use wordperch_manager_api::{Code, Problem};

use super::silent;
use crate::Reach;

const CONNECT: Duration = Duration::from_secs(10);
const ANSWER: Duration = Duration::from_mins(1);
const LARGEST: usize = 8 * 1024 * 1024;
const NETWORK: &str = "This computer can't reach that server. Check the address and the network.";

pub(super) struct Reply {
    pub(super) status: u16,
    pub(super) body: Value,
}

pub(super) struct Talk {
    server: String,
    client: reqwest::Client,
    runtime: tokio::runtime::Runtime,
}

impl Talk {
    pub(super) fn with(server: &str) -> Result<Self, Problem> {
        let broken = || Problem::new(Code::Failed, "This computer couldn't prepare a secure connection.");
        Ok(Self {
            server: server.to_owned(),
            client: wordperch_net::client(CONNECT, ANSWER).ok_or_else(broken)?,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| broken())?,
        })
    }

    pub(super) fn send(
        &self,
        method: &str,
        path: &str,
        key: Option<&str>,
        body: Option<&Value>,
    ) -> Result<Reply, Problem> {
        let method = Method::from_bytes(method.as_bytes())
            .map_err(|_| Problem::new(Code::BadArguments, "That isn't a request method."))?;
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.server))
            .header(ORIGIN, &self.server);
        if let Some(key) = key {
            request = request.header(AUTHORIZATION, format!("Bearer {key}"));
        }
        if let Some(body) = body {
            request = request.header(CONTENT_TYPE, "application/json").body(body.to_string());
        }
        self.runtime
            .block_on(answered(request))
            .map_err(|reach| self.unreachable(reach))
    }

    fn unreachable(&self, reach: Reach) -> Problem {
        let told = |code, why| silent(&self.server, why, code);
        match reach {
            Reach::Unknown => told(Code::AddressUnknown, "has a name nobody knows").because(NETWORK),
            Reach::Closed => told(Code::AddressClosed, "refuses connections").because(NETWORK),
            Reach::Silent => told(Code::AddressSilent, "didn't answer").because(NETWORK),
            Reach::Elsewhere => told(Code::AddressElsewhere, "sent an answer that is too large"),
            Reach::Certificate(why) => told(Code::CertificateRefused, why),
            Reach::Untrusted => told(
                Code::CertificateUntrusted,
                "has a certificate from an issuer that isn't publicly trusted",
            ),
        }
    }
}

async fn answered(request: reqwest::RequestBuilder) -> Result<Reply, Reach> {
    let mut answer = request.send().await.map_err(|error| Reach::of(&error))?;
    let status = answer.status().as_u16();
    let mut text = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|error| Reach::of(&error))? {
        text.extend_from_slice(&part);
        if text.len() > LARGEST {
            return Err(Reach::Elsewhere);
        }
    }
    let body = serde_json::from_slice(&text).unwrap_or(Value::Null);
    Ok(Reply { status, body })
}
