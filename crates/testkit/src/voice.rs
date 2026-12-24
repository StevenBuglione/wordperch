mod calls;
#[path = "../../../plugins/voice-agents/realtime/src/service.rs"]
mod realtime;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::Value;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{Response as Refusal, StatusCode};
pub use wordperch_voice_api::checks;

pub use calls::{Calls, NoScreen, run};
use checks::Service;

pub const KEY: &str = "voice-test-key-0123456789";

type Make = Arc<dyn Fn() -> Box<dyn Service + Send> + Send + Sync>;

#[derive(Debug, Default)]
struct Log {
    asked: Vec<String>,
    heard: Vec<Value>,
    open: usize,
    refuses: Option<u16>,
}

struct State {
    path: &'static str,
    greeting: Option<Value>,
    make: Make,
    log: Mutex<Log>,
    cut: watch::Sender<u64>,
}

impl State {
    fn log(&self) -> MutexGuard<'_, Log> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct VoiceServer {
    address: String,
    state: Arc<State>,
    serving: JoinHandle<()>,
}

impl std::fmt::Debug for VoiceServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceServer")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl VoiceServer {
    pub async fn realtime() -> std::io::Result<Self> {
        let make = || {
            let service: Box<dyn Service + Send> = Box::new(realtime::Voices::default());
            service
        };
        Self::start("/v1/realtime", Some(realtime::greeting()), Arc::new(make)).await
    }

    pub async fn start(path: &'static str, greeting: Option<Value>, make: Make) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?.to_string();
        let state = Arc::new(State {
            path,
            greeting,
            make,
            log: Mutex::default(),
            cut: watch::Sender::new(0),
        });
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

    pub fn asked(&self) -> Vec<String> {
        self.state.log().asked.clone()
    }

    pub fn heard(&self) -> Vec<Value> {
        self.state.log().heard.clone()
    }

    pub fn open(&self) -> usize {
        self.state.log().open
    }

    pub fn refuses(&self, status: Option<u16>) {
        self.state.log().refuses = status;
    }

    pub fn cutter(&self) -> Arc<dyn Fn() + Send + Sync> {
        let state = Arc::clone(&self.state);
        Arc::new(move || state.cut.send_modify(|count| *count += 1))
    }

    pub fn cut(&self) {
        self.cutter()();
    }
}

impl Drop for VoiceServer {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

async fn accept(listener: TcpListener, state: Arc<State>) {
    while let Ok((stream, _)) = listener.accept().await {
        drop(tokio::spawn(serve(stream, Arc::clone(&state))));
    }
}

fn refusal(status: u16) -> ErrorResponse {
    let mut refusal = Refusal::new(Some(format!("refused {KEY}")));
    *refusal.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    refusal
}

fn admit(state: &State, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    let authorization = request.headers().get("authorization");
    let key = authorization.and_then(|value| value.to_str().ok()).unwrap_or_default();
    let mut log = state.log();
    log.asked.push(format!("{} {key}", request.uri()));
    if let Some(status) = log.refuses {
        return Err(refusal(status));
    }
    if request.uri().path() != state.path {
        return Err(refusal(404));
    }
    if !key.is_empty() && key != format!("Bearer {KEY}") {
        return Err(refusal(401));
    }
    Ok(response)
}

async fn serve(stream: TcpStream, state: Arc<State>) {
    let mut cut = state.cut.subscribe();
    let admitted = |request: &Request, response: Response| admit(&state, request, response);
    let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(stream, admitted).await else {
        return;
    };
    state.log().open += 1;
    let mut service = (state.make)();
    let mut answers: Vec<Value> = state.greeting.iter().cloned().collect();
    loop {
        let mut gone = false;
        for answer in answers.drain(..) {
            gone |= socket.send(Message::text(answer.to_string())).await.is_err();
        }
        let frame = tokio::select! {
            _ = cut.changed() => break,
            frame = socket.next() => frame,
        };
        let text = match frame {
            Some(Ok(Message::Text(text))) if !gone => text,
            Some(Ok(Message::Ping(_) | Message::Pong(_))) if !gone => continue,
            _ => break,
        };
        let message: Value = serde_json::from_str(text.as_str()).unwrap_or_default();
        answers = service.hears(&message);
        state.log().heard.push(message);
    }
    state.log().open -= 1;
}
