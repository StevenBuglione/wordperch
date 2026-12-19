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

pub const PING: &str = r#"{"type":"ping"}"#;

#[derive(Debug, Clone)]
pub enum Frame {
    Text(String),
    Binary(Vec<u8>),
    Close,
}

#[derive(Debug, Clone, Copy)]
pub struct Talk<'a> {
    pub send: &'a [Frame],
    pub frames: usize,
    pub seconds: u64,
}

impl Client {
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
        let body = if streamed {
            json!({ "lines": ndjson(response) })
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

    pub fn websocket(&self, who: As<'_>, target: &str, origin: Option<&str>, talk: Talk<'_>) -> anyhow::Result<Reply> {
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
                let headers = handshake_headers(&response);
                let read = exchange_frames(&mut socket, talk)?;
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

fn ndjson(response: reqwest::blocking::Response) -> Vec<Value> {
    let mut read = Vec::new();
    for line in BufReader::new(response).lines() {
        let Ok(line) = line else { break };
        if !line.is_empty() {
            read.push(serde_json::from_str(&line).unwrap_or(Value::String(line)));
        }
    }
    read
}

fn handshake_headers(response: &tungstenite::handshake::client::Response) -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    for (name, value) in response.headers() {
        if let (Ok(name), Ok(value)) = (
            reqwest::header::HeaderName::from_bytes(name.as_ref()),
            reqwest::header::HeaderValue::from_bytes(value.as_bytes()),
        ) {
            headers.append(name, value);
        }
    }
    headers
}

fn exchange_frames(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>, talk: Talk<'_>) -> anyhow::Result<Vec<Value>> {
    let Talk { send, frames, seconds } = talk;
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
    drop(socket.close(None));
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
