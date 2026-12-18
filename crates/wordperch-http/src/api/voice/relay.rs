//! Sessions Kotlin answers. Rust learns which book a session is about only from its first frame, after the upgrade,
//! so a case Rust leaves to Kotlin (a lent book, a book Kotlin's own exception refuses) can't be forwarded as a
//! request. Nothing has been sent to the reader yet: the session is opened again on Kotlin with the reader's headers
//! and first frame, and the frames pass between the two from then on.

use axum::http::{HeaderMap, Uri, header};
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::ClientRequestBuilder;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use wordperch_intelligence::voice::{Incoming, Outgoing, Socket};

/// Where Kotlin's own session is, and the reader's headers that open it.
#[derive(Debug, Clone)]
pub(super) struct Relay {
    authority: String,
    target: String,
    headers: Vec<(String, String)>,
}

/// Headers the handshake to Kotlin makes for itself.
const OWN: [header::HeaderName; 9] = [
    header::HOST,
    header::CONNECTION,
    header::UPGRADE,
    header::SEC_WEBSOCKET_KEY,
    header::SEC_WEBSOCKET_VERSION,
    header::SEC_WEBSOCKET_EXTENSIONS,
    header::SEC_WEBSOCKET_ACCEPT,
    header::CONTENT_LENGTH,
    header::TRANSFER_ENCODING,
];

impl Relay {
    pub(super) fn new(authority: &str, uri: &Uri, headers: &HeaderMap) -> Self {
        let headers = headers
            .iter()
            .filter(|(name, _)| !OWN.contains(name))
            .filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())))
            .collect();
        Self {
            authority: authority.to_owned(),
            target: uri.path_and_query().map_or("/", |p| p.as_str()).to_owned(),
            headers,
        }
    }

    /// Opens the session on Kotlin with `first`, then passes frames both ways until either side ends.
    pub(super) async fn run(&self, socket: &mut Socket, first: Incoming) {
        let Some(mut kotlin) = self.open().await else {
            return socket
                .outgoing
                .send(Outgoing::Close(1011, String::new()))
                .await
                .unwrap_or(());
        };
        if kotlin.send(message(first)).await.is_err() {
            return;
        }
        loop {
            tokio::select! {
                frame = socket.incoming.recv() => {
                    let Some(frame) = frame else {
                        let _ = kotlin.close(None).await;
                        return;
                    };
                    if kotlin.send(message(frame)).await.is_err() {
                        return;
                    }
                }
                answer = kotlin.next() => {
                    let frame = match answer {
                        Some(Ok(Message::Text(text))) => Outgoing::Text(text.as_str().to_owned()),
                        Some(Ok(Message::Binary(data))) => Outgoing::Binary(data.to_vec()),
                        Some(Ok(Message::Close(Some(close)))) => Outgoing::Close(close.code.into(), close.reason.as_str().to_owned()),
                        Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => continue,
                        // Kotlin went without a close: so does the reader's socket.
                        Some(Ok(Message::Close(None)) | Err(_)) | None => return,
                    };
                    let last = matches!(frame, Outgoing::Close(..));
                    if socket.outgoing.send(frame).await.is_err() || last {
                        return;
                    }
                }
            }
        }
    }

    async fn open(&self) -> Option<tokio_tungstenite::WebSocketStream<TcpStream>> {
        let uri: Uri = format!("ws://{}{}", self.authority, self.target).parse().ok()?;
        let request = self
            .headers
            .iter()
            .fold(ClientRequestBuilder::new(uri), |request, (name, value)| {
                request.with_header(name.clone(), value.clone())
            });
        let stream = TcpStream::connect(&self.authority).await.ok()?;
        stream.set_nodelay(true).ok()?;
        // Kotlin bounds what it sends to the reader, not this relay.
        let config = WebSocketConfig::default().max_message_size(None).max_frame_size(None);
        let (kotlin, _) = tokio_tungstenite::client_async_with_config(request, stream, Some(config))
            .await
            .ok()?;
        Some(kotlin)
    }
}

fn message(frame: Incoming) -> Message {
    match frame {
        Incoming::Text(text) => Message::text(text),
        Incoming::Binary(data) => Message::binary(data),
    }
}
