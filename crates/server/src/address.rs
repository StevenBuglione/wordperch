use std::path::PathBuf;

use axum::Router;
use axum::serve::Listener;
use tokio::net::UnixStream;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use wordperch_address::visitors::Visitors;
use wordperch_address_api::visitor::Visitor;
use wordperch_address_api::{KEPT_FILE, Kept};

pub(crate) fn folder() -> Option<PathBuf> {
    std::env::var_os("WORDPERCH_ADDRESS_DIR")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
}

pub(crate) fn kept_origin() -> Option<String> {
    let text = std::fs::read_to_string(folder()?.join(KEPT_FILE)).ok()?;
    Kept::read(&text)?.in_use().map(str::to_owned)
}

struct Door(Visitors);

impl Listener for Door {
    type Io = UnixStream;
    type Addr = Visitor;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.0.next().await {
            Some(visit) => visit,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(Visitor::Internet)
    }
}

pub(crate) fn receive(app: Router, told: watch::Receiver<bool>) -> Option<JoinHandle<std::io::Result<()>>> {
    let visitors = Visitors::at(folder()?)
        .inspect_err(|error| tracing::warn!(%error, "nobody can visit through the secure address"))
        .ok()?;
    let server = axum::serve(Door(visitors), app).with_graceful_shutdown(crate::doors::closed(told));
    Some(tokio::spawn(async move { server.await }))
}
