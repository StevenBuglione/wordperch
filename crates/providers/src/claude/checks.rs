use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use tokio::time::Instant;

const KEPT: Duration = Duration::from_mins(5);

pub(super) type Plugin = Arc<dyn Any + Send + Sync>;

#[derive(Default)]
struct Account {
    changes: u64,
    changing: usize,
    connected: Option<Check>,
    looking: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Default)]
pub(super) struct Checks(Mutex<HashMap<String, Account>>);

pub(super) struct Check {
    changes: u64,
    at: Instant,
    program: String,
    plugin: Weak<dyn Any + Send + Sync>,
}

impl Checks {
    pub(super) fn of(self: &Arc<Self>, reader: &str) -> Known {
        Known {
            checks: Arc::clone(self),
            reader: reader.to_owned(),
        }
    }

    fn accounts(&self) -> MutexGuard<'_, HashMap<String, Account>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone)]
pub(super) struct Known {
    checks: Arc<Checks>,
    reader: String,
}

impl Known {
    fn account<T>(&self, change: impl FnOnce(&mut Account) -> T) -> T {
        change(self.checks.accounts().entry(self.reader.clone()).or_default())
    }

    pub(super) fn looking(&self) -> Arc<tokio::sync::Mutex<()>> {
        self.account(|account| Arc::clone(&account.looking))
    }

    pub(super) fn begin(&self, program: &str, plugin: &Plugin) -> Check {
        Check {
            changes: self.account(|account| account.changes),
            at: Instant::now(),
            program: program.to_owned(),
            plugin: Arc::downgrade(plugin),
        }
    }

    pub(super) fn keep(&self, check: Check) {
        self.account(|account| {
            if account.changing == 0 && account.changes == check.changes {
                account.connected = Some(check);
            }
        });
    }

    pub(super) fn connected(&self, program: &str, plugin: &Plugin) -> bool {
        self.account(|account| {
            account.connected.as_ref().is_some_and(|check| {
                check.at.elapsed() < KEPT
                    && check.program == program
                    && std::ptr::addr_eq(check.plugin.as_ptr(), Arc::as_ptr(plugin))
            })
        })
    }

    pub(super) fn forget(&self) {
        self.account(|account| {
            account.changes += 1;
            account.connected = None;
        });
    }

    pub(super) fn changing(&self) -> Changing {
        self.forget();
        self.account(|account| account.changing += 1);
        Changing(self.clone())
    }
}

pub(super) struct Changing(Known);

impl Drop for Changing {
    fn drop(&mut self) {
        self.0
            .account(|account| account.changing = account.changing.saturating_sub(1));
        self.0.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin() -> Plugin {
        Arc::new(String::new())
    }

    fn kept(plugin: &Plugin) -> (Arc<Checks>, Known) {
        let checks = Arc::new(Checks::default());
        let ann = checks.of("ann");
        ann.keep(ann.begin("c1", plugin));
        assert!(ann.connected("c1", plugin));
        (checks, ann)
    }

    #[tokio::test(start_paused = true)]
    async fn a_check_is_kept_for_five_minutes_from_when_it_began() {
        let plugin = plugin();
        let checks = Arc::new(Checks::default());
        let ann = checks.of("ann");
        let check = ann.begin("c1", &plugin);
        tokio::time::advance(Duration::from_mins(2)).await;
        ann.keep(check);
        tokio::time::advance(Duration::from_mins(3) - Duration::from_millis(1)).await;
        assert!(ann.connected("c1", &plugin));
        tokio::time::advance(Duration::from_millis(1)).await;
        assert!(!ann.connected("c1", &plugin));
    }

    #[tokio::test]
    async fn a_check_counts_for_one_reader_one_program_and_one_plugin() {
        let installed = plugin();
        let (checks, ann) = kept(&installed);
        assert!(!checks.of("ben").connected("c1", &installed));
        assert!(!ann.connected("c2", &installed), "the program was updated");
        assert!(!ann.connected("c1", &plugin()), "the plugin was updated");
        assert!(!Arc::new(Checks::default()).of("ann").connected("c1", &installed));
    }

    #[tokio::test]
    async fn a_check_that_began_before_a_change_is_never_kept() {
        let plugin = plugin();
        let (_checks, ann) = kept(&plugin);
        let before = ann.begin("c1", &plugin);
        let changing = ann.changing();
        assert!(!ann.connected("c1", &plugin));
        let during = ann.begin("c1", &plugin);
        ann.keep(before);
        assert!(!ann.connected("c1", &plugin), "it saw the account from before");
        ann.keep(during);
        assert!(!ann.connected("c1", &plugin), "the account is still changing");
        let during = ann.begin("c1", &plugin);
        drop(changing);
        ann.keep(during);
        assert!(!ann.connected("c1", &plugin), "it may have seen either account");
        ann.keep(ann.begin("c1", &plugin));
        assert!(ann.connected("c1", &plugin));
    }

    #[tokio::test]
    async fn the_first_of_two_changes_to_end_doesnt_end_the_other() {
        let plugin = plugin();
        let (_checks, ann) = kept(&plugin);
        let (first, second) = (ann.changing(), ann.changing());
        drop(first);
        ann.keep(ann.begin("c1", &plugin));
        assert!(!ann.connected("c1", &plugin));
        drop(second);
        ann.keep(ann.begin("c1", &plugin));
        assert!(ann.connected("c1", &plugin));
    }
}
