use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::serve::Listener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

const LAST_ANSWERS: Duration = Duration::from_secs(10);

pub(crate) struct Doors {
    closing: watch::Sender<bool>,
    open: Vec<JoinHandle<std::io::Result<()>>>,
}

pub(crate) async fn closed(mut told: watch::Receiver<bool>) {
    drop(told.wait_for(|closing| *closing).await);
}

impl Doors {
    pub(crate) fn open(listener: impl Listener<Addr = SocketAddr>, app: Router, rehearsal: bool) -> Self {
        let (closing, told) = watch::channel(false);
        let visitors = (!rehearsal)
            .then(|| crate::address::receive(app.clone(), told.clone()))
            .flatten();
        let local = axum::serve(listener, app).with_graceful_shutdown(closed(told));
        let local = tokio::spawn(async move { local.await });
        Self {
            closing,
            open: std::iter::once(local).chain(visitors).collect(),
        }
    }

    pub(crate) async fn close(self) {
        self.closing.send_replace(true);
        let all = async {
            for door in self.open {
                drop(door.await);
            }
        };
        drop(tokio::time::timeout(LAST_ANSWERS, all).await);
    }
}
