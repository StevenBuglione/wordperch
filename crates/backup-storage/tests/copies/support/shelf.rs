use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use bytes::Bytes;
use wordperch_backup_storage_api::{FOLDER, Failure, Page, Pending, Storage, Stored, Upload};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) what: &'static str,
    pub(crate) name: String,
    pub(crate) bytes: Bytes,
}

impl Asked {
    pub(crate) fn writes(&self) -> bool {
        matches!(self.what, "store" | "begin" | "add" | "finish")
    }
}

type Begun = (String, BTreeMap<u32, Bytes>);
type Mood = Box<dyn FnMut(&Asked) -> Option<Failure> + Send>;

#[derive(Default)]
pub(crate) struct Shelf {
    files: Mutex<BTreeMap<String, (Bytes, i64)>>,
    uploads: Mutex<BTreeMap<String, Begun>>,
    mood: Mutex<Option<Mood>>,
    asked: Mutex<Vec<Asked>>,
    started: AtomicUsize,
    clock: AtomicI64,
}

impl std::fmt::Debug for Shelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shelf")
    }
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().expect("a lock")
}

impl Shelf {
    pub(crate) fn days(&self, day: i64) {
        self.clock.store(day * 86_400, Ordering::Relaxed);
    }

    pub(crate) fn suffers(&self, mood: impl FnMut(&Asked) -> Option<Failure> + Send + 'static) {
        *held(&self.mood) = Some(Box::new(mood));
    }

    pub(crate) fn recovers(&self) {
        *held(&self.mood) = None;
    }

    pub(crate) fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut *held(&self.asked))
    }

    pub(crate) fn names(&self) -> Vec<String> {
        held(&self.files).keys().cloned().collect()
    }

    pub(crate) fn named(&self, part: &str) -> Vec<String> {
        self.names().into_iter().filter(|name| name.contains(part)).collect()
    }

    pub(crate) fn uploads(&self) -> usize {
        held(&self.uploads).len()
    }

    pub(crate) fn bytes(&self, name: &str) -> Bytes {
        held(&self.files)[name].0.clone()
    }

    pub(crate) fn put(&self, name: &str, bytes: impl Into<Bytes>) {
        let now = self.clock.load(Ordering::Relaxed);
        held(&self.files).insert(name.to_owned(), (bytes.into(), now));
    }

    pub(crate) fn take(&self, name: &str) -> Bytes {
        held(&self.files).remove(name).expect("a file").0
    }

    fn ask(&self, what: &'static str, name: &str, bytes: Bytes) -> Result<(), Failure> {
        let ok = name.strip_prefix(FOLDER).is_some_and(|rest| !rest.contains(".."));
        if !ok || (name == FOLDER && what != "list") {
            return Err(Failure::Failed("outside the folder".to_owned()));
        }
        let asked = Asked {
            what,
            name: name.to_owned(),
            bytes,
        };
        let failure = held(&self.mood).as_mut().and_then(|mood| mood(&asked));
        held(&self.asked).push(asked);
        failure.map_or(Ok(()), Err)
    }
}

fn answer<'a, T: Send + 'a>(answer: Result<T, Failure>) -> Pending<'a, T> {
    Box::pin(async move { answer })
}

impl Storage for Shelf {
    fn store<'a>(&'a self, name: &'a str, bytes: Bytes) -> Pending<'a, ()> {
        answer(self.ask("store", name, bytes.clone()).map(|()| self.put(name, bytes)))
    }

    fn begin<'a>(&'a self, name: &'a str) -> Pending<'a, String> {
        answer(self.ask("begin", name, Bytes::new()).map(|()| {
            let id = format!("upload-{}", self.started.fetch_add(1, Ordering::Relaxed));
            held(&self.uploads).insert(id.clone(), (name.to_owned(), BTreeMap::new()));
            id
        }))
    }

    fn add<'a>(&'a self, upload: &'a Upload, part: u32, bytes: Bytes) -> Pending<'a, String> {
        answer(self.ask("add", &upload.name, bytes.clone()).and_then(|()| {
            let mut uploads = held(&self.uploads);
            let (_, parts) = uploads.get_mut(&upload.id).ok_or(Failure::NotFound)?;
            parts.insert(part, bytes);
            Ok(format!("receipt-{part}"))
        }))
    }

    fn finish<'a>(&'a self, upload: &'a Upload, receipts: &'a [String]) -> Pending<'a, ()> {
        answer(self.ask("finish", &upload.name, Bytes::new()).and_then(|()| {
            let (name, parts) = held(&self.uploads).remove(&upload.id).ok_or(Failure::NotFound)?;
            assert_eq!(parts.len(), receipts.len());
            let whole: Vec<u8> = parts.into_values().flatten().collect();
            self.put(&name, whole);
            Ok(())
        }))
    }

    fn give_up<'a>(&'a self, upload: &'a Upload) -> Pending<'a, ()> {
        answer(self.ask("give up", &upload.name, Bytes::new()).map(|()| {
            held(&self.uploads).remove(&upload.id);
        }))
    }

    fn unfinished<'a>(&'a self, prefix: &'a str) -> Pending<'a, Vec<Upload>> {
        answer(self.ask("list", prefix, Bytes::new()).map(|()| {
            let uploads = held(&self.uploads);
            uploads
                .iter()
                .filter(|(_, (name, _))| name.starts_with(prefix))
                .map(|(id, (name, _))| Upload {
                    id: id.clone(),
                    name: name.clone(),
                })
                .collect()
        }))
    }

    fn read<'a>(&'a self, name: &'a str, offset: u64, length: u64) -> Pending<'a, Bytes> {
        answer(self.ask("read", name, Bytes::new()).and_then(|()| {
            let files = held(&self.files);
            let (bytes, _) = files.get(name).ok_or(Failure::NotFound)?;
            let start = usize::try_from(offset).expect("a size").min(bytes.len());
            let end = usize::try_from(offset + length).expect("a size").min(bytes.len());
            Ok(bytes.slice(start..end))
        }))
    }

    fn list<'a>(&'a self, prefix: &'a str, after: Option<&'a str>, limit: u32) -> Pending<'a, Page> {
        answer(self.ask("list", prefix, Bytes::new()).map(|()| {
            let limit = usize::try_from(limit).expect("a size");
            let files = held(&self.files);
            let mut found = files
                .iter()
                .filter(|(name, _)| name.starts_with(prefix) && after.is_none_or(|after| name.as_str() > after));
            let files: Vec<Stored> = found
                .by_ref()
                .take(limit)
                .map(|(name, (bytes, changed))| Stored {
                    name: name.clone(),
                    size: u64::try_from(bytes.len()).expect("a size"),
                    changed: Some(*changed),
                })
                .collect();
            let next = files
                .last()
                .filter(|_| found.next().is_some())
                .map(|file| file.name.clone());
            Page { files, next }
        }))
    }

    fn delete<'a>(&'a self, name: &'a str) -> Pending<'a, ()> {
        answer(self.ask("delete", name, Bytes::new()).map(|()| {
            held(&self.files).remove(name);
        }))
    }
}
