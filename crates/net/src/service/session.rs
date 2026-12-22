use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use futures_util::{SinkExt as _, StreamExt as _};
use reqwest::header;
use reqwest::{RequestBuilder, StatusCode, Upgraded};
use sha1::{Digest as _, Sha1};
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite;
use tungstenite::protocol::{Role, WebSocketConfig};
use zeroize::Zeroizing;

use super::{ANSWER, IDLE, MAX_SENT, ServiceError, accepted, failure};

const SHORTEST_KEY: usize = 12;
const ACCEPT: &[u8] = b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Binary(Vec<u8>),
}

pub struct Session {
    socket: WebSocketStream<Upgraded>,
    key: Option<Zeroizing<String>>,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

fn ended() -> ServiceError {
    ServiceError::Failed("The connection to the service ended early.".into())
}

impl Session {
    pub(super) async fn open(request: RequestBuilder, secret: Option<Zeroizing<String>>) -> Result<Self, ServiceError> {
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let mut nonce = [0_u8; 16];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut nonce).map_err(|_| ended())?;
        let key = encode(&nonce);
        let response = timeout(
            ANSWER,
            request
                .header(header::CONNECTION, "Upgrade")
                .header(header::UPGRADE, "websocket")
                .header(header::SEC_WEBSOCKET_VERSION, "13")
                .header(header::SEC_WEBSOCKET_KEY, &key)
                .send(),
        )
        .await
        .map_err(|_| ServiceError::Timeout)?
        .map_err(|error| failure(&error))?;
        accepted(&response)?;
        let expected = encode(&Sha1::new().chain_update(&key).chain_update(ACCEPT).finalize());
        let answered = response.headers().get(header::SEC_WEBSOCKET_ACCEPT);
        if response.status() != StatusCode::SWITCHING_PROTOCOLS
            || answered.is_none_or(|value| value.as_bytes() != expected.as_bytes())
        {
            return Err(ServiceError::Failed(
                "The service doesn't offer a live connection there.".into(),
            ));
        }
        let upgraded = response.upgrade().await.map_err(|error| failure(&error))?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_SENT))
            .max_frame_size(Some(MAX_SENT));
        Ok(Self {
            socket: WebSocketStream::from_raw_socket(upgraded, Role::Client, Some(config)).await,
            key: secret.filter(|key| key.len() >= SHORTEST_KEY),
        })
    }

    pub async fn send(&mut self, message: Message) -> Result<(), ServiceError> {
        let (length, message) = match message {
            Message::Text(text) => (text.len(), tungstenite::Message::text(text)),
            Message::Binary(bytes) => (bytes.len(), tungstenite::Message::binary(bytes)),
        };
        if length > MAX_SENT {
            return Err(ServiceError::Refused("Messages are limited to 1 MiB.".into()));
        }
        timeout(IDLE, self.socket.send(message))
            .await
            .map_err(|_| ServiceError::Timeout)?
            .map_err(|_| ended())
    }

    pub async fn receive(&mut self, within: Duration) -> Result<Option<Message>, ServiceError> {
        timeout(within, self.next()).await.unwrap_or(Err(ServiceError::Timeout))
    }

    fn text(&self, text: &str) -> Result<Message, ServiceError> {
        if self.key.as_ref().is_some_and(|key| text.contains(key.as_str())) {
            return Err(ServiceError::Failed("The service sent back its key.".into()));
        }
        Ok(Message::Text(text.to_owned()))
    }

    pub async fn next(&mut self) -> Result<Option<Message>, ServiceError> {
        while let Some(frame) = self.socket.next().await {
            match frame.map_err(|_| ended())? {
                tungstenite::Message::Text(text) => return self.text(text.as_str()).map(Some),
                tungstenite::Message::Binary(bytes) => return Ok(Some(Message::Binary(bytes.into()))),
                tungstenite::Message::Close(_) => break,
                tungstenite::Message::Ping(_) | tungstenite::Message::Pong(_) | tungstenite::Message::Frame(_) => {}
            }
        }
        Ok(None)
    }
}
