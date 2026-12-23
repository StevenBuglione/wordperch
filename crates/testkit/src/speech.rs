use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
pub use wordperch_speech_api::contract::{FIRST, KEY, LAST, Reply, Service, VOICE};

#[derive(Debug, Default)]
struct State {
    reply: Mutex<Option<Reply>>,
    asked: Mutex<Vec<String>>,
    abandoned: Mutex<bool>,
    finish: Notify,
}

#[derive(Debug)]
pub struct SpeechService {
    address: String,
    state: Arc<State>,
    serving: JoinHandle<()>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SpeechService {
    pub async fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(State::default());
        let serving = tokio::spawn(accept(listener, Arc::clone(&state)));
        Ok(Self {
            address,
            state,
            serving,
        })
    }

    pub fn address(&self) -> &str {
        &self.address
    }
}

impl Drop for SpeechService {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

impl Service for SpeechService {
    fn replies(&self, reply: Reply) {
        *held(&self.state.reply) = Some(reply);
    }

    fn finishes(&self) {
        self.state.finish.notify_one();
    }

    fn asked(&self) -> Vec<String> {
        held(&self.state.asked).clone()
    }

    fn abandoned(&self) -> bool {
        *held(&self.state.abandoned)
    }
}

async fn accept(listener: TcpListener, state: Arc<State>) {
    while let Ok((stream, _)) = listener.accept().await {
        drop(tokio::spawn(Arc::clone(&state).serve(stream)));
    }
}

pub(crate) async fn request(stream: &mut TcpStream) -> std::io::Result<(String, String)> {
    let mut read = Vec::new();
    let mut part = [0_u8; 4096];
    loop {
        let count = stream.read(&mut part).await?;
        read.extend(part.iter().take(count));
        let text = String::from_utf8_lossy(&read).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if body.len() >= length {
                return Ok((head.to_owned(), body.to_owned()));
            }
        }
        if count == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
    }
}

async fn whole(stream: &mut TcpStream, status: u16, kind: &str, body: &str) -> std::io::Result<()> {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: {kind}\r\nRetry-After: 7\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await
}

async fn part(stream: &mut TcpStream, bytes: &[u8]) -> std::io::Result<()> {
    stream.write_all(format!("{:x}\r\n", bytes.len()).as_bytes()).await?;
    stream.write_all(bytes).await?;
    stream.write_all(b"\r\n").await
}

impl State {
    async fn serve(self: Arc<Self>, mut stream: TcpStream) -> std::io::Result<()> {
        let (head, body) = request(&mut stream).await?;
        if !head.contains(&format!("Bearer {KEY}")) {
            return whole(&mut stream, 401, "application/json", "{}").await;
        }
        if head.starts_with("GET /v1/audio/voices ") {
            let voices = format!(r#"{{"voices":["{VOICE}",{{"id":"tenor","name":"Tenor","language":"en"}}]}}"#);
            return whole(&mut stream, 200, "application/json", &voices).await;
        }
        if !head.starts_with("POST /v1/audio/speech ") {
            return whole(&mut stream, 404, "application/json", "{}").await;
        }
        held(&self.asked).push(body.clone());
        let reply = *held(&self.reply);
        match reply {
            None => whole(&mut stream, 503, "application/json", "{}").await,
            Some(Reply::Page) => whole(&mut stream, 200, "text/html", &format!("<html>{KEY} {body}")).await,
            Some(Reply::Refuses { status, code }) => {
                let error = serde_json::json!({"error": {"code": code, "message": format!("{KEY} {body}")}});
                whole(&mut stream, status, "application/json", &error.to_string()).await
            }
            Some(Reply::Cut) => {
                self.begin(&mut stream).await?;
                stream.shutdown().await
            }
            Some(Reply::Audio) => self.speak(stream).await,
        }
    }

    async fn begin(&self, stream: &mut TcpStream) -> std::io::Result<()> {
        let head = b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nTransfer-Encoding: chunked\r\n\r\n";
        stream.write_all(head).await?;
        part(stream, FIRST).await
    }

    async fn speak(&self, mut stream: TcpStream) -> std::io::Result<()> {
        self.begin(&mut stream).await?;
        let mut byte = [0_u8; 1];
        tokio::select! {
            () = self.finish.notified() => {}
            _ = stream.read(&mut byte) => {
                *held(&self.abandoned) = true;
                return Ok(());
            }
        }
        part(&mut stream, LAST).await?;
        stream.write_all(b"0\r\n\r\n").await
    }
}
