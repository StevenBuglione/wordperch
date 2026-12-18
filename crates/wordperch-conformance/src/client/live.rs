//! Replies that aren't one body (#268): an NDJSON stream read line by line, a WebSocket's frames, and the MCP
//! endpoint's JSON-RPC, each recorded as one exchange so two servers compare alike.
//!
//! - [`Client::stream`] records `{"lines": [...]}`: each line as JSON (as text when it isn't), keep-alive pings
//!   left out because how many arrive depends on timing ([`PING`]).
//! - [`Client::websocket`] records method `WEBSOCKET`, status 101 (or the refusal's status) and
//!   `{"frames": [...]}`: text frames as JSON or text, binary frames as their length and SHA-256, and the close
//!   frame's code and reason.
//! - [`Client::mcp`] records a `POST /mcp` with an agent's bearer token and no `Origin`, as an agent sends it. The
//!   server's version in `initialize` is masked by the comparison (`serverInfo.version`).

use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use reqwest::Method;
use serde_json::{Value, json};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use super::{As, Client, Judge, Reply};

/// A task stream's keep-alive line, which [`Client::stream`] leaves out.
pub const PING: &str = r#"{"type":"ping"}"#;

/// What a scenario sends on a WebSocket.
#[derive(Debug, Clone)]
pub enum Frame {
    Text(String),
    Binary(Vec<u8>),
    Close,
}

impl Client {
    /// Reads an NDJSON stream until `until` accepts a line, `lines` lines have come, it ends or `seconds` pass, then
    /// hangs up. Pings never count. It accepts anything, as a browser's `fetch` does.
    pub fn stream(
        &self,
        who: As<'_>,
        target: &str,
        lines: usize,
        seconds: u64,
        until: impl Fn(&Value) -> bool,
    ) -> anyhow::Result<Reply> {
        let response = self
            .request(Method::GET, who, target, &[("Accept", "*/*")])
            .timeout(Duration::from_secs(seconds))
            .send()
            .with_context(|| format!("GET {target}"))?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        self.counted("GET", target, status, &headers);
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let mut read = Vec::new();
        let mut reader = BufReader::new(response);
        let mut line = String::new();
        while read.len() < lines && Instant::now() < deadline {
            line.clear();
            // A timeout ends the stream as the deadline would.
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let text = line.trim_end_matches('\n');
            if text == PING || text.is_empty() {
                continue;
            }
            let value = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()));
            let done = until(&value);
            read.push(value);
            if done {
                break;
            }
        }
        let reply = Reply {
            status,
            body: Some(json!({ "lines": read })),
            headers,
            raw: None,
        };
        if self.record {
            self.record("GET", target, &reply, Judge::Status);
        }
        Ok(reply)
    }

    /// POSTs `body` to a route that answers with an NDJSON stream when it accepts the request (a study page), and
    /// reads the stream to its end, or for `seconds`. A refusal is an ordinary JSON reply, recorded as one.
    pub fn post_stream(&self, who: As<'_>, target: &str, body: &Value, seconds: u64) -> anyhow::Result<Reply> {
        let response = self
            .request(Method::POST, who, target, &[("Accept", "*/*")])
            .json(body)
            .timeout(Duration::from_secs(seconds))
            .send()
            .with_context(|| format!("POST {target}"))?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        self.counted("POST", target, status, &headers);
        let streamed = headers
            .get("content-type")
            .is_some_and(|t| t.as_bytes().starts_with(b"application/x-ndjson"));
        let mut read = Vec::new();
        let body = if streamed {
            for line in BufReader::new(response).lines() {
                let Ok(line) = line else { break };
                if !line.is_empty() {
                    read.push(serde_json::from_str(&line).unwrap_or(Value::String(line)));
                }
            }
            json!({ "lines": read })
        } else {
            response.json().unwrap_or(Value::Null)
        };
        let reply = Reply {
            status,
            body: Some(body),
            headers,
            raw: None,
        };
        if self.record {
            self.record(
                "POST",
                target,
                &reply,
                if streamed { Judge::Status } else { Judge::Whole },
            );
        }
        Ok(reply)
    }

    /// Opens a WebSocket at `target` with this client's `Origin` (or `origin`; empty sends none) and `who`'s
    /// credentials, sends `send` in order, and reads until the server closes, `frames` frames have come or `seconds`
    /// pass.
    pub fn websocket(
        &self,
        who: As<'_>,
        target: &str,
        origin: Option<&str>,
        send: &[Frame],
        frames: usize,
        seconds: u64,
    ) -> anyhow::Result<Reply> {
        let url = format!("{}{target}", self.origin.replacen("http", "ws", 1));
        let mut request = url.as_str().into_client_request()?;
        let origin = origin.unwrap_or(&self.origin);
        if !origin.is_empty() {
            request.headers_mut().insert("Origin", origin.parse()?);
        }
        match who {
            As::Nobody => {}
            As::Cookie(cookie) => {
                request.headers_mut().insert("Cookie", cookie.parse()?);
            }
            As::Bearer(key) => {
                request
                    .headers_mut()
                    .insert("Authorization", format!("Bearer {key}").parse()?);
            }
        }
        let reply = match tungstenite::connect(request) {
            Ok((mut socket, response)) => {
                let mut headers = reqwest::header::HeaderMap::new();
                for (name, value) in response.headers() {
                    if let (Ok(name), Ok(value)) = (
                        reqwest::header::HeaderName::from_bytes(name.as_ref()),
                        reqwest::header::HeaderValue::from_bytes(value.as_bytes()),
                    ) {
                        headers.append(name, value);
                    }
                }
                let read = exchange_frames(&mut socket, send, frames, seconds)?;
                Reply {
                    status: response.status().as_u16(),
                    body: Some(json!({ "frames": read })),
                    headers,
                    raw: None,
                }
            }
            Err(tungstenite::Error::Http(refused)) => Reply {
                status: refused.status().as_u16(),
                body: refused.body().as_ref().and_then(|b| serde_json::from_slice(b).ok()),
                headers: reqwest::header::HeaderMap::new(),
                raw: None,
            },
            Err(error) => bail!("WebSocket {target}: {error}"),
        };
        if self.record {
            self.record("WEBSOCKET", target, &reply, Judge::Status);
        }
        Ok(reply)
    }

    /// One JSON-RPC message (or any text, to check a refusal) to `POST /mcp`, as an agent sends it: its bearer
    /// `token` (none when `None`), no `Origin`, JSON or an event stream accepted, plus `headers`.
    pub fn mcp(&self, token: Option<&str>, message: &str, headers: &[(&str, &str)]) -> anyhow::Result<Reply> {
        let mut all = vec![
            ("Origin", ""),
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/event-stream"),
        ];
        all.extend_from_slice(headers);
        let who = token.map_or(As::Nobody, As::Bearer);
        self.send(
            Method::POST,
            who,
            "/mcp",
            Some(&Value::String(message.to_owned())),
            &all,
        )
    }
}

/// Sends `send`, then reads frames as [`Client::websocket`] records them.
fn exchange_frames(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    send: &[Frame],
    frames: usize,
    seconds: u64,
) -> anyhow::Result<Vec<Value>> {
    if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream.set_read_timeout(Some(Duration::from_secs(seconds)))?;
    }
    for frame in send {
        let message = match frame {
            Frame::Text(text) => Message::text(text.clone()),
            Frame::Binary(bytes) => Message::binary(bytes.clone()),
            Frame::Close => Message::Close(None),
        };
        socket.send(message)?;
    }
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut read = Vec::new();
    while read.len() < frames && Instant::now() < deadline {
        let Ok(message) = socket.read() else { break };
        match message {
            Message::Text(text) => {
                read.push(serde_json::from_str(&text).unwrap_or_else(|_| Value::String(text.to_string())));
            }
            Message::Binary(bytes) => read.push(json!({ "binary": bytes.len(), "sha256": sha256(&bytes) })),
            Message::Close(close) => {
                read.push(json!({ "close": close.as_ref().map(|c| u16::from(c.code)), "reason": close.as_ref().map(|c| c.reason.to_string()) }));
                break;
            }
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
        }
    }
    let _ = socket.close(None);
    Ok(read)
}

fn sha256(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}
