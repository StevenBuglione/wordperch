use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock, watch};

#[derive(Default)]
pub(super) struct Rooms(Mutex<HashMap<String, Arc<Room>>>);

struct Room {
    held: Arc<RwLock<()>>,
    leave: watch::Sender<u64>,
    closing: AtomicBool,
}

pub(super) struct Alone {
    pub(super) leave: watch::Receiver<u64>,
    room: Arc<Room>,
    _held: OwnedRwLockWriteGuard<()>,
}

impl Alone {
    pub(super) fn closing(&self) {
        self.room.closing.store(true, Ordering::Release);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Patience {
    pub(super) busy: Duration,
    pub(super) closing: Duration,
}

impl Rooms {
    fn of(&self, reader: &str) -> Arc<Room> {
        let mut rooms = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let room = rooms.entry(reader.to_owned()).or_insert_with(|| {
            Arc::new(Room {
                held: Arc::default(),
                leave: watch::Sender::new(0),
                closing: AtomicBool::new(false),
            })
        });
        Arc::clone(room)
    }

    pub(super) fn shared(&self, reader: &str) -> Option<OwnedRwLockReadGuard<()>> {
        Arc::clone(&self.of(reader).held).try_read_owned().ok()
    }

    pub(super) async fn alone(&self, reader: &str, patience: Patience) -> Option<Alone> {
        let room = self.of(reader);
        let free = Arc::clone(&room.held).write_owned();
        tokio::pin!(free);
        let held = match tokio::time::timeout(patience.busy, &mut free).await {
            Ok(held) => held,
            Err(_) if room.closing.load(Ordering::Acquire) => {
                tokio::time::timeout(patience.closing, free).await.ok()?
            }
            Err(_) => return None,
        };
        room.closing.store(false, Ordering::Release);
        Some(Alone {
            leave: room.leave.subscribe(),
            room,
            _held: held,
        })
    }

    pub(super) async fn after_voice(&self, reader: &str, limit: Duration) -> Option<OwnedRwLockReadGuard<()>> {
        if let Some(held) = self.shared(reader) {
            return Some(held);
        }
        let room = self.of(reader);
        room.leave.send_modify(|asked| *asked += 1);
        tokio::time::timeout(limit, Arc::clone(&room.held).read_owned())
            .await
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRIEF: Patience = Patience {
        busy: Duration::from_millis(20),
        closing: Duration::from_secs(5),
    };

    #[tokio::test]
    async fn a_new_conversation_waits_for_one_that_is_closing() {
        let rooms = Rooms::default();
        let call = rooms.alone("ann", BRIEF).await.unwrap();
        assert!(rooms.alone("ann", BRIEF).await.is_none(), "still talking");
        call.closing();
        let ends = async {
            tokio::time::sleep(BRIEF.busy * 3).await;
            drop(call);
        };
        let (next, ()) = tokio::join!(rooms.alone("ann", BRIEF), ends);
        let next = next.unwrap();
        assert!(rooms.alone("ann", BRIEF).await.is_none(), "the new one isn't closing");
        next.closing();
        let short = Patience {
            closing: BRIEF.busy,
            ..BRIEF
        };
        assert!(rooms.alone("ann", short).await.is_none(), "it never closed");
    }

    #[tokio::test]
    async fn one_conversation_has_the_account_to_itself() {
        let rooms = Rooms::default();
        let task = rooms.shared("ann").unwrap();
        assert!(rooms.shared("ann").is_some() && rooms.alone("ann", BRIEF).await.is_none());
        drop(task);
        let mut call = rooms.alone("ann", BRIEF).await.unwrap();
        assert!(rooms.alone("ann", BRIEF).await.is_none() && rooms.shared("ann").is_none());
        assert!(rooms.alone("bob", BRIEF).await.is_some());

        let short = Duration::from_millis(20);
        assert!(rooms.after_voice("ann", short).await.is_none());
        call.leave.changed().await.unwrap();
        let ends = async {
            tokio::task::yield_now().await;
            drop(call);
        };
        let (left, ()) = tokio::join!(rooms.after_voice("ann", Duration::from_secs(5)), ends);
        assert!(left.is_some());
    }
}
