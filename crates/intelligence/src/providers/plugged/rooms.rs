use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock, watch};

#[derive(Default)]
pub(super) struct Rooms(Mutex<HashMap<String, Arc<Room>>>);

struct Room {
    held: Arc<RwLock<()>>,
    leave: watch::Sender<u64>,
}

pub(super) struct Alone {
    pub(super) leave: watch::Receiver<u64>,
    _held: OwnedRwLockWriteGuard<()>,
}

impl Rooms {
    fn of(&self, reader: &str) -> Arc<Room> {
        let mut rooms = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let room = rooms.entry(reader.to_owned()).or_insert_with(|| {
            Arc::new(Room {
                held: Arc::default(),
                leave: watch::Sender::new(0),
            })
        });
        Arc::clone(room)
    }

    pub(super) fn shared(&self, reader: &str) -> Option<OwnedRwLockReadGuard<()>> {
        Arc::clone(&self.of(reader).held).try_read_owned().ok()
    }

    pub(super) fn alone(&self, reader: &str) -> Option<Alone> {
        let room = self.of(reader);
        let held = Arc::clone(&room.held).try_write_owned().ok()?;
        Some(Alone {
            leave: room.leave.subscribe(),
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

    #[tokio::test]
    async fn one_conversation_has_the_account_to_itself() {
        let rooms = Rooms::default();
        let task = rooms.shared("ann").unwrap();
        assert!(rooms.shared("ann").is_some() && rooms.alone("ann").is_none());
        drop(task);
        let mut call = rooms.alone("ann").unwrap();
        assert!(rooms.alone("ann").is_none() && rooms.shared("ann").is_none());
        assert!(rooms.alone("bob").is_some());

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
