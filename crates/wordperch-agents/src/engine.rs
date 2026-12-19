use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use bytes::Bytes;
use futures_util::Stream;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::Request;
use hyper_util::rt::TokioIo;
use serde_json::Value;
use tokio::io::AsyncWrite;

use crate::Error;

pub const VERSION: &str = "/v1.41";
pub const OK: &[u16] = &[200, 201, 204, 304];
const REPLY_LIMIT: usize = 64 << 20;

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub body: Bytes,
}

impl Reply {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn json(&self) -> Result<Value, Error> {
        let text = self.text();
        let text = text.trim();
        if text.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(text).map_err(|e| Error::engine(format!("The engine's reply was not JSON: {e}")))
    }
}

pub struct Attached {
    pub output: Pin<Box<dyn Stream<Item = Result<bollard::container::LogOutput, bollard::errors::Error>> + Send>>,
    pub input: Pin<Box<dyn AsyncWrite + Send>>,
}

impl std::fmt::Debug for Attached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Attached")
    }
}

#[derive(Clone)]
pub struct Engine {
    socket: PathBuf,
    docker: Option<bollard::Docker>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EngineApi")
    }
}

impl Engine {
    pub fn new(socket: &Path) -> Self {
        let version = bollard::ClientVersion {
            major_version: 1,
            minor_version: 41,
        };
        let docker = socket
            .to_str()
            .and_then(|path| bollard::Docker::connect_with_socket(path, 60, &version).ok());
        Self {
            socket: socket.to_owned(),
            docker,
        }
    }

    pub async fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<(Vec<u8>, &str)>,
        timeout: Duration,
    ) -> Result<Reply, Error> {
        let line = format!("{method} {}", path.split('?').next().unwrap_or(""));
        let work = async {
            let stream = tokio::net::UnixStream::connect(&self.socket)
                .await
                .map_err(|e| Error::engine(format!("The container engine did not answer: {e}")))?;
            let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
                .await
                .map_err(|e| Error::engine(format!("The container engine did not answer: {e}")))?;
            tokio::spawn(connection);
            let mut request = Request::builder().method(method).uri(path).header("Host", "engine");
            let bytes = match body {
                Some((bytes, kind)) => {
                    request = request.header("Content-Type", kind);
                    bytes
                }
                None => Vec::new(),
            };
            let request = request
                .body(Full::new(Bytes::from(bytes)))
                .map_err(|e| Error::engine(format!("{line}: {e}")))?;
            let response = sender
                .send_request(request)
                .await
                .map_err(|e| Error::engine(format!("{line} failed: {e}")))?;
            let status = response.status().as_u16();
            let body = Limited::new(response.into_body(), REPLY_LIMIT)
                .collect()
                .await
                .map_err(|e| Error::engine(format!("{line} failed: {e}")))?
                .to_bytes();
            Ok(Reply { status, body })
        };
        tokio::time::timeout(timeout, work)
            .await
            .map_err(|_| Error::engine(format!("{line} timed out")))?
    }

    pub async fn call(&self, method: &str, path: &str, body: Option<&Value>, ok: &[u16]) -> Result<Reply, Error> {
        self.call_for(method, path, body, ok, Duration::from_secs(60)).await
    }

    pub async fn call_for(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        ok: &[u16],
        timeout: Duration,
    ) -> Result<Reply, Error> {
        let body = body.map(|b| (b.to_string().into_bytes(), "application/json"));
        let reply = self
            .exchange(method, &format!("{VERSION}{path}"), body, timeout)
            .await?;
        checked(method, path, reply, ok)
    }

    pub async fn json(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Error> {
        self.call(method, path, body, OK).await?.json()
    }

    pub async fn raw(&self, method: &str, path: &str) -> Result<Reply, Error> {
        self.exchange(method, path, None, Duration::from_secs(30)).await
    }

    pub async fn tar(&self, method: &str, path: &str, archive: Vec<u8>, ok: &[u16]) -> Result<Reply, Error> {
        let reply = self
            .exchange(
                method,
                &format!("{VERSION}{path}"),
                Some((archive, "application/x-tar")),
                Duration::from_secs(600),
            )
            .await?;
        checked(method, path, reply, ok)
    }

    pub async fn attach(&self, container: &str) -> Result<Attached, Error> {
        let docker = self
            .docker
            .as_ref()
            .ok_or_else(|| Error::engine("The container engine did not answer"))?;
        let options = bollard::query_parameters::AttachContainerOptions {
            stream: true,
            stdin: true,
            stdout: true,
            stderr: true,
            ..Default::default()
        };
        let attached = docker
            .attach_container(container, Some(options))
            .await
            .map_err(|e| Error::engine(format!("POST /containers/{container}/attach failed: {e}")))?;
        Ok(Attached {
            output: attached.output,
            input: attached.input,
        })
    }
}

fn checked(method: &str, path: &str, reply: Reply, ok: &[u16]) -> Result<Reply, Error> {
    if ok.contains(&reply.status) {
        return Ok(reply);
    }
    let text = crate::take(&reply.text(), 300);
    Err(Error::engine(format!(
        "{method} {} returned {}: {text}",
        path.split('?').next().unwrap_or(""),
        reply.status
    )))
}

pub fn encode(value: &str) -> String {
    const SET: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'*')
        .remove(b' ');
    percent_encoding::utf8_percent_encode(value, SET)
        .to_string()
        .replace(' ', "+")
}

pub(crate) fn quote(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}
