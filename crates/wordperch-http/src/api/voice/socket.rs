//! The voice socket's connection, as Kotlin's Ktor `WebSockets` runs it (`Main.kt`): a ping every 15 seconds that
//! must be answered within 30 or the socket closes `1011 Ping timeout`; frames and messages of at most 64 KiB, a
//! larger one closing it `1009 Frame is too big: N`; the server's frames unmasked and the client's taken either way.
//!
//! The session sees only the reader's text and binary frames ([`Incoming`]) and sends its own ([`Outgoing`]); pings,
//! pongs and the closing handshake happen here.

use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};
use tokio_tungstenite::tungstenite::error::CapacityError;
use wordperch_intelligence::voice::{Incoming, Outgoing, Socket};

/// Ktor's `maxFrameSize`, which bounds a whole message too.
pub(super) const MAX_FRAME: usize = 64 * 1024;
/// How long the closing handshake may take once this side closed.
const LINGER: Duration = Duration::from_secs(10);

/// Ktor's `pingPeriodMillis` and `timeoutMillis`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Timing {
    pub(super) period: Duration,
    pub(super) timeout: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            period: Duration::from_secs(15),
            timeout: Duration::from_secs(30),
        }
    }
}

/// The upgrade with Ktor's limits.
pub(super) fn limited(upgrade: WebSocketUpgrade) -> WebSocketUpgrade {
    upgrade
        .max_frame_size(MAX_FRAME)
        .max_message_size(MAX_FRAME)
        .accept_unmasked_frames(true)
}

/// What the reading half tells the writing half.
enum Control {
    Pong(Vec<u8>),
    TooBig(usize),
}

/// Runs `session` over `socket` until it returns and the connection has closed.
pub(super) async fn run<F, Fut>(socket: WebSocket, timing: Timing, session: F)
where
    F: FnOnce(Socket) -> Fut,
    Fut: Future<Output = ()>,
{
    let (sink, stream) = socket.split();
    let (incoming, from_reader) = mpsc::channel(64);
    let (to_writer, outgoing) = mpsc::channel(64);
    let (control, controls) = mpsc::channel(8);
    let (ended, ending) = tokio::sync::watch::channel(false);
    let reader = tokio::spawn(read(stream, incoming, control, ending));
    let writer = tokio::spawn(write(sink, outgoing, controls, timing, ended));
    session(Socket {
        incoming: from_reader,
        outgoing: to_writer,
    })
    .await;
    let closed = writer.await.unwrap_or(false);
    let abort = reader.abort_handle();
    // Once this side closed, the reader has a while to answer; a session that ended without closing drops it.
    if !closed || tokio::time::timeout(LINGER, reader).await.is_err() {
        abort.abort();
    }
}

/// The reader's frames, until the connection or this side closes it.
async fn read(
    mut stream: SplitStream<WebSocket>,
    incoming: mpsc::Sender<Incoming>,
    control: mpsc::Sender<Control>,
    mut ended: tokio::sync::watch::Receiver<bool>,
) {
    let mut incoming = Some(incoming);
    loop {
        let message = tokio::select! {
            message = stream.next() => message,
            _ = ended.wait_for(|e| *e), if incoming.is_some() => {
                incoming = None;
                continue;
            }
        };
        let frame = match message {
            None => return,
            Some(Err(error)) => {
                if let Some(size) = too_big(error) {
                    let _ = control.send(Control::TooBig(size)).await;
                }
                return;
            }
            Some(Ok(Message::Text(text))) => Incoming::Text(text.as_str().to_owned()),
            Some(Ok(Message::Binary(data))) => Incoming::Binary(data.to_vec()),
            Some(Ok(Message::Pong(data))) => {
                let _ = control.send(Control::Pong(data.to_vec())).await;
                continue;
            }
            // tungstenite answers a ping and a close itself; the frames end once its answer to a close is out.
            Some(Ok(Message::Ping(_) | Message::Close(_))) => continue,
        };
        if let Some(sender) = &incoming
            && sender.send(frame).await.is_err()
        {
            incoming = None;
        }
    }
}

/// The size of a frame or message over the limit.
fn too_big(error: axum::Error) -> Option<usize> {
    let error = error.into_inner();
    match error.downcast_ref::<tokio_tungstenite::tungstenite::Error>()? {
        tokio_tungstenite::tungstenite::Error::Capacity(CapacityError::MessageTooLong { size, .. }) => Some(*size),
        _ => None,
    }
}

/// Where the pinger stands.
enum Ping {
    /// The next ping is due then.
    Due(Instant),
    /// This ping must be answered by then.
    Waiting(Vec<u8>, Instant),
}

/// The session's frames and the pings, until this side closed or the connection failed. Whether it sent a close.
async fn write(
    mut sink: SplitSink<WebSocket, Message>,
    mut outgoing: mpsc::Receiver<Outgoing>,
    mut controls: mpsc::Receiver<Control>,
    timing: Timing,
    ended: tokio::sync::watch::Sender<bool>,
) -> bool {
    let mut ping = Ping::Due(Instant::now() + timing.period);
    let close = loop {
        let at = match &ping {
            Ping::Due(at) | Ping::Waiting(_, at) => *at,
        };
        tokio::select! {
            biased;
            control = controls.recv() => match control {
                Some(Control::TooBig(size)) => break Some((1009, format!("Frame is too big: {size}"))),
                Some(Control::Pong(data)) => {
                    if matches!(&ping, Ping::Waiting(sent, _) if *sent == data) {
                        ping = Ping::Due(Instant::now() + timing.period);
                    }
                }
                None => break None,
            },
            frame = outgoing.recv() => match frame {
                None => break None,
                Some(Outgoing::Close(code, reason)) => break Some((code, reason)),
                Some(Outgoing::Text(text)) => {
                    if sink.send(Message::text(text)).await.is_err() {
                        break None;
                    }
                }
                Some(Outgoing::Binary(data)) => {
                    if sink.send(Message::binary(data)).await.is_err() {
                        break None;
                    }
                }
            },
            () = sleep_until(at) => match ping {
                Ping::Due(_) => {
                    let payload = payload();
                    if sink.send(Message::Ping(payload.clone().into())).await.is_err() {
                        break None;
                    }
                    ping = Ping::Waiting(payload, Instant::now() + timing.timeout);
                }
                Ping::Waiting(..) => break Some((1011, "Ping timeout".to_owned())),
            },
        }
    };
    let _ = ended.send(true);
    let Some((code, reason)) = close else { return false };
    let frame = CloseFrame {
        code,
        reason: truncated(reason).into(),
    };
    sink.send(Message::Close(Some(frame))).await.is_ok()
}

/// Ktor's ping payload: `[ping <64 hex digits> ping]`.
fn payload() -> Vec<u8> {
    let mut random = [0_u8; 32];
    let _ = getrandom::fill(&mut random);
    format!("[ping {} ping]", wordperch_crypto::tokens::to_hex(&random)).into_bytes()
}

/// `CloseReason.truncated`: a close reason fits in 123 bytes, cut on a character.
fn truncated(mut reason: String) -> String {
    if reason.len() > 123 {
        let mut at = 123;
        while !reason.is_char_boundary(at) {
            at -= 1;
        }
        reason.truncate(at);
    }
    reason
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

    use super::*;
    use axum::routing::get;
    use tokio_tungstenite::tungstenite::Message as Client;
    use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

    /// A socket that echoes text with this module's limits and `timing`, and the address it listens on.
    async fn echo(timing: Timing) -> String {
        let app = axum::Router::new().route(
            "/live",
            get(move |upgrade: WebSocketUpgrade| async move {
                limited(upgrade).on_upgrade(move |ws| {
                    run(ws, timing, |mut socket| async move {
                        while let Some(frame) = socket.incoming.recv().await {
                            if let Incoming::Text(text) = frame {
                                let _ = socket.outgoing.send(Outgoing::Text(text)).await;
                            }
                        }
                    })
                })
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("ws://{address}/live")
    }

    async fn connect(url: &str) -> tokio_tungstenite::WebSocketStream<tokio::net::TcpStream> {
        let address = url.trim_start_matches("ws://").trim_end_matches("/live");
        let stream = tokio::net::TcpStream::connect(address).await.unwrap();
        tokio_tungstenite::client_async(url, stream).await.unwrap().0
    }

    fn quick() -> Timing {
        Timing {
            period: Duration::from_millis(100),
            timeout: Duration::from_millis(300),
        }
    }

    /// What Talk does where Kotlin's handler threw (an `offset` object, the library failing): the session returns
    /// without a close, and the reader's socket ends without a close frame, as Ktor's did.
    #[tokio::test]
    async fn a_session_that_ends_without_a_close_drops_the_connection() {
        let app = axum::Router::new().route(
            "/live",
            get(|upgrade: WebSocketUpgrade| async move {
                limited(upgrade).on_upgrade(|ws| {
                    run(ws, Timing::default(), |mut socket| async move {
                        let _first = socket.incoming.recv().await;
                    })
                })
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let mut client = connect(&format!("ws://{address}/live")).await;
        client
            .send(Client::text(r#"{"type":"open","offset":{}}"#))
            .await
            .unwrap();
        match client.next().await {
            None | Some(Err(_)) => {}
            Some(Ok(other)) => panic!("no frame, not even a close: {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_frame_over_64_kib_closes_the_socket() {
        let url = echo(Timing::default()).await;
        let mut client = connect(&url).await;
        client.send(Client::binary(vec![0; MAX_FRAME + 1])).await.unwrap();
        let Some(Ok(Client::Close(Some(close)))) = client.next().await else {
            panic!("closes")
        };
        assert_eq!(close.code, CloseCode::Size);
        assert_eq!(close.reason.as_str(), format!("Frame is too big: {}", MAX_FRAME + 1));
    }

    #[tokio::test]
    async fn answered_pings_keep_the_socket_and_an_unanswered_one_closes_it() {
        let url = echo(quick()).await;
        let mut client = connect(&url).await;
        client.send(Client::text("one")).await.unwrap();
        let mut pings = 0;
        let deadline = tokio::time::Instant::now() + Duration::from_millis(700);
        while let Ok(Some(Ok(message))) = tokio::time::timeout_at(deadline, client.next()).await {
            match message {
                Client::Ping(data) => {
                    let data = String::from_utf8(data.to_vec()).unwrap();
                    assert!(
                        data.starts_with("[ping ") && data.ends_with(" ping]") && data.len() == 76,
                        "{data}"
                    );
                    pings += 1;
                }
                Client::Text(text) => assert_eq!(text.as_str(), "one"),
                other => panic!("{other:?}"),
            }
        }
        assert!(pings >= 2, "pings {pings}");
        // Not read, so not answered: the socket closes `1011 Ping timeout`.
        tokio::time::sleep(Duration::from_millis(600)).await;
        let close = loop {
            match client.next().await {
                Some(Ok(Client::Close(close))) => break close.unwrap(),
                Some(Ok(_)) => {}
                other => panic!("{other:?}"),
            }
        };
        assert_eq!((u16::from(close.code), close.reason.as_str()), (1011, "Ping timeout"));
    }
}
