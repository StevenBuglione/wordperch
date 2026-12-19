use std::fmt::Write as _;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::held;

#[derive(Debug, Clone)]
pub(crate) struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    headers: Vec<(&'static str, String)>,
}

impl Reply {
    pub(crate) fn json(body: &str) -> Self {
        Self::bytes("application/json", body.as_bytes().to_vec())
    }

    pub(crate) const fn bytes(kind: &'static str, body: Vec<u8>) -> Self {
        Self {
            status: 200,
            kind,
            body,
            headers: Vec::new(),
        }
    }

    pub(crate) const fn status(status: u16) -> Self {
        Self {
            status,
            kind: "",
            body: Vec::new(),
            headers: Vec::new(),
        }
    }

    pub(crate) fn header(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.to_owned()));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) method: String,
    pub(crate) target: String,
    pub(crate) key: Option<String>,
    pub(crate) body: String,
}

type Routes = Arc<Vec<(&'static str, Reply)>>;

#[derive(Debug)]
pub(crate) struct Upstream {
    address: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    stopped: Arc<AtomicBool>,
}

impl Upstream {
    pub(crate) fn start(routes: &[(&'static str, Reply)]) -> Result<Self, String> {
        let listener = held("a loopback port", TcpListener::bind("127.0.0.1:0"))?;
        let address = held("its address", listener.local_addr())?;
        let routes: Routes = Arc::new(routes.to_vec());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stopped = Arc::new(AtomicBool::new(false));
        let (flag, log) = (Arc::clone(&stopped), Arc::clone(&seen));
        std::thread::spawn(move || accept(&listener, &routes, &log, &flag));
        Ok(Self { address, seen, stopped })
    }

    pub(crate) fn base(&self) -> String {
        format!("http://{}/", self.address)
    }

    pub(crate) fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        drop(TcpStream::connect(self.address));
    }
}

fn accept(listener: &TcpListener, routes: &Routes, log: &Arc<Mutex<Vec<Seen>>>, stopped: &AtomicBool) {
    for stream in listener.incoming() {
        if stopped.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let (routes, log) = (Arc::clone(routes), Arc::clone(log));
        std::thread::spawn(move || serve(stream, &routes, &log));
    }
}

pub(crate) fn closed() -> Result<String, String> {
    let listener = held("a loopback port", TcpListener::bind("127.0.0.1:0"))?;
    let address = held("its address", listener.local_addr())?;
    drop(listener);
    Ok(format!("http://{address}/"))
}

fn serve(stream: TcpStream, routes: &Routes, log: &Mutex<Vec<Seen>>) {
    let Ok(clone) = stream.try_clone() else { return };
    let Some(seen) = read(&mut BufReader::new(clone)) else {
        return;
    };
    let path = seen.target.split('?').next().unwrap_or_default();
    let reply = routes
        .iter()
        .find(|(route, _)| path.strip_prefix("/api/") == Some(route))
        .map_or_else(|| Reply::status(404), |(_, reply)| reply.clone());
    log.lock().unwrap_or_else(PoisonError::into_inner).push(seen);
    respond(stream, &reply);
}

fn read(reader: &mut BufReader<TcpStream>) -> Option<Seen> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut words = line.split_whitespace();
    let (method, target) = (words.next()?.to_owned(), words.next()?.to_owned());
    let (mut key, mut length) = (None, 0usize);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? <= 2 {
            break;
        }
        let (name, value) = header.split_once(':')?;
        match name.trim().to_ascii_lowercase().as_str() {
            "x-api-key" => key = Some(value.trim().to_owned()),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Seen {
        method,
        target,
        key,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn respond(mut stream: TcpStream, reply: &Reply) {
    let mut head = format!(
        "HTTP/1.1 {} Stand-in\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    if !reply.kind.is_empty() {
        let _ = write!(head, "Content-Type: {}\r\n", reply.kind);
    }
    for (name, value) in &reply.headers {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head.push_str("\r\n");
    let sent = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(&reply.body))
        .and_then(|()| stream.flush())
        .and_then(|()| stream.shutdown(Shutdown::Write));
    if sent.is_ok() {
        let mut rest = [0; 1];
        drop(stream.read(&mut rest));
    }
}
