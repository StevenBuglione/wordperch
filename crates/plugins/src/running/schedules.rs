use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::Duration;

use super::{Running, lock};
use crate::manifest::FOLDERS;

const CARRIES_ON_AFTER: Duration = Duration::from_secs(1);

impl Running {
    pub(super) fn schedule(self: &Arc<Self>) {
        let mut handles = lock(&self.schedules);
        for schedule in &self.contributions.schedules {
            let every = Duration::from_secs(u64::from(schedule.every_seconds));
            let name = schedule.name.clone();
            let weak: Weak<Self> = Arc::downgrade(self);
            let wakes = Wakes {
                stopping: self.stopping.subscribe(),
                nudged: self.nudged.subscribe(),
            };
            handles.push(tokio::spawn(repeat(weak, name, every, wakes)));
        }
    }

    pub(crate) fn nudge(&self) {
        self.nudged.send_replace(());
    }

    fn reads_folders(&self) -> bool {
        self.env.granted.contains(FOLDERS)
    }
}

struct Wakes {
    stopping: tokio::sync::watch::Receiver<bool>,
    nudged: tokio::sync::watch::Receiver<()>,
}

async fn repeat(weak: Weak<Running>, name: String, every: Duration, mut wakes: Wakes) {
    let at_once = weak.upgrade().is_some_and(|running| running.reads_folders());
    let mut wait = if at_once { Duration::ZERO } else { every };
    loop {
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            Ok(()) = wakes.nudged.changed() => {}
            _ = wakes.stopping.wait_for(|stop| *stop) => return,
        }
        wakes.nudged.mark_unchanged();
        wait = every;
        let Some(running) = weak.upgrade() else { return };
        if running.closing() {
            return;
        }
        let ticked = running.tick(&name).await;
        if let Some(films) = &running.env.films {
            films.tell();
        }
        if let Err(error) = ticked {
            (running.env.services.log)(&format!(
                "plugin {} warning: scheduled task '{name}' failed ({error})",
                running.env.id
            ));
        } else if running.env.unfinished.swap(false, Ordering::AcqRel) {
            wait = every.min(CARRIES_ON_AFTER);
        }
    }
}
