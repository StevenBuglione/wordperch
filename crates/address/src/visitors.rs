use std::io;
use std::path::PathBuf;
use std::time::Duration;

use tokio::io::AsyncReadExt as _;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;
use wordperch_address_api::VISITOR_SOCKET;
use wordperch_address_api::visitor::{LONGEST, Visitor};

use crate::files::Files;
use crate::link::{is_own_user, listen};

const INTRODUCES_WITHIN: Duration = Duration::from_secs(10);
const WAITING: usize = 64;

#[derive(Debug)]
pub struct Visitors {
    ready: mpsc::Receiver<(UnixStream, Visitor)>,
}

async fn introduction(stream: &mut UnixStream) -> Option<Visitor> {
    let length = usize::from(stream.read_u16().await.ok()?);
    if length > LONGEST {
        return None;
    }
    let mut text = vec![0; length];
    stream.read_exact(&mut text).await.ok()?;
    serde_json::from_slice(&text).ok()
}

async fn welcome(mut stream: UnixStream, ready: mpsc::Sender<(UnixStream, Visitor)>) {
    if !is_own_user(&stream).await {
        return;
    }
    if let Ok(Some(visitor)) = tokio::time::timeout(INTRODUCES_WITHIN, introduction(&mut stream)).await {
        drop(ready.send((stream, visitor)).await);
    }
}

async fn receive(listener: UnixListener, ready: mpsc::Sender<(UnixStream, Visitor)>) {
    loop {
        tokio::select! {
            () = ready.closed() => return,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => drop(tokio::spawn(welcome(stream, ready.clone()))),
                Err(error) => {
                    tracing::warn!(%error, "a visitor to the secure address could not be let in");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }
}

impl Visitors {
    pub fn at(folder: PathBuf) -> io::Result<Self> {
        let listener = listen(&Files::at(folder, PathBuf::new()), VISITOR_SOCKET)?;
        let (sender, ready) = mpsc::channel(WAITING);
        drop(tokio::spawn(receive(listener, sender)));
        Ok(Self { ready })
    }

    pub async fn next(&mut self) -> Option<(UnixStream, Visitor)> {
        self.ready.recv().await
    }
}
