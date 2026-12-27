use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use wordperch_providers::keys::Keys;
use wordperch_providers::readers::{ReaderProviders, SIGN_IN_SECONDS};
use wordperch_providers::{
    AccountProvider, AccountStatus, BoxFuture, Declaration, Disconnection, Failure, Problem, SignIn, Surface,
    TaskRequest, TaskResult,
};
use wordperch_store::Store;

use super::{Act, Recorded, declaration, request, scripted, store};

fn keys() -> Keys {
    Keys {
        statuses: |_, _, _| Ok(Vec::new()),
        opened: |_, _, _, _, _| Ok(None),
        mark_used: |_, _, _, _| Ok(()),
        link: |_, _, _, _, _, _| Ok(String::new()),
        replace_if: |_, _, _, _, _, _, _| Ok(false),
        needs_relink: |_, _, _, _| Ok(()),
        remove: |_, _, _, _| Ok(()),
        noted: |tx, reader, provider, what, _| {
            tx.execute(
                "INSERT INTO server_setting(name,value) VALUES('note.'||(SELECT coalesce(max(rowid),0)+1 FROM server_setting),?)",
                [format!("{reader} {provider} {what:?}")],
            )?;
            Ok(())
        },
    }
}

fn notes(store: &Store) -> Vec<String> {
    let read = |db: &rusqlite::Connection| {
        let mut found = db.prepare("SELECT value FROM server_setting WHERE name LIKE 'note.%' ORDER BY rowid")?;
        let rows = found.query_map([], |row| row.get(0))?;
        Ok::<_, wordperch_store::Error>(rows.collect::<rusqlite::Result<_>>()?)
    };
    store.read(read).unwrap()
}

struct AtTheProvider(Arc<AtomicBool>);

impl SignIn for AtTheProvider {
    fn authorize_url(&self) -> &'static str {
        "https://openrouter.ai/device"
    }
    fn domain(&self) -> &'static str {
        "openrouter.ai"
    }
    fn prepare(&self, _pasted: &str) -> Result<String, Failure> {
        Err(Failure::new(Problem::SignInCodeFormat))
    }
    fn submit(&self, _code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async { Err(Failure::new(Problem::SignInFailed)) })
    }
    fn finished(&self) -> Option<bool> {
        self.0.load(Ordering::SeqCst).then_some(true)
    }
    fn cancel(&self) {}
}

struct Device(Declaration, Arc<AtomicBool>);

impl AccountProvider for Device {
    fn declaration(&self) -> &Declaration {
        &self.0
    }
    fn status<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }
    fn begin_sign_in<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        let begun: Box<dyn SignIn> = Box::new(AtTheProvider(Arc::clone(&self.1)));
        Box::pin(async { Ok(begun) })
    }
    fn disconnect<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async { Ok(Disconnection::Absent) })
    }
    fn run(&self, _request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(async { Err(Failure::new(Problem::Failed)) })
    }
}

#[tokio::test]
async fn a_sign_in_finished_at_the_provider_is_noted_once_even_when_nobody_was_watching() {
    let (_dir, store) = store();
    let (finished, time) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicI64::new(100)));
    let clock = Arc::clone(&time);
    let readers = ReaderProviders::new(Arc::new(Device(declaration(), Arc::clone(&finished))))
        .remembering(&store)
        .noting(keys())
        .clock(Arc::new(move || clock.load(Ordering::SeqCst)));
    let begun = readers.begin("ann", Surface::Phone).await.unwrap();
    assert_eq!(readers.progress("ann", &begun.id), "waiting");
    readers.cancel_sign_in("ann", &begun.id);
    assert_eq!(notes(&store), [""; 0], "a sign-in given up is no sign-in");
    let watched = readers.begin("ann", Surface::Phone).await.unwrap();
    finished.store(true, Ordering::SeqCst);
    assert_eq!(readers.progress("ann", &watched.id), "connected");
    assert_eq!(readers.progress("ann", &watched.id), "cancelled");
    assert_eq!(notes(&store), ["ann openrouter SignedIn"]);
    readers.begin("ann", Surface::Phone).await.unwrap();
    time.fetch_add(SIGN_IN_SECONDS, Ordering::SeqCst);
    readers.handoff("ann", Surface::Phone).unwrap();
    assert_eq!(notes(&store).len(), 2, "it finished before anyone asked");
    readers.disconnect("ann").await.unwrap();
    assert_eq!(notes(&store).len(), 2, "nothing was signed out");
}

#[tokio::test]
async fn a_sign_out_and_a_refused_sign_in_are_noted_and_an_unconfirmed_sign_out_is_not() {
    let (_dir, store) = store();
    let (provider, readers) = scripted(Act::Fail(Problem::SignedOut), None);
    let readers = readers.remembering(&store).noting(keys());
    for _ in 0..2 {
        readers
            .run("ann", request("explain"), &Recorded::new())
            .await
            .unwrap_err();
    }
    assert_eq!(notes(&store), ["ann openrouter Refused"]);
    *provider.leaves.lock().unwrap() = Disconnection::Unconfirmed;
    assert!(!readers.disconnect("ann").await.unwrap().removed);
    assert_eq!(notes(&store).len(), 1);
    *provider.leaves.lock().unwrap() = Disconnection::Removed;
    assert!(readers.disconnect("ann").await.unwrap().removed);
    assert_eq!(notes(&store), ["ann openrouter Refused", "ann openrouter SignedOut"]);
}
