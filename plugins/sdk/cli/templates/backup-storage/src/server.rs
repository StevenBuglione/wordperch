use serde::Deserialize;
use wordperch_plugin::backup_storage::{
    Answer, Content, Method, Page, Receiver, Request, StorageFailure, Stored, Upload,
};

#[derive(Deserialize)]
struct Listed {
    files: Vec<Entry>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    size: u64,
    changed: Option<i64>,
}

#[derive(Deserialize)]
struct Started {
    upload: String,
}

#[derive(Deserialize)]
struct Uploads {
    uploads: Vec<Open>,
}

#[derive(Deserialize)]
struct Open {
    name: String,
    upload: String,
}

fn accepted(answer: Answer) -> Result<Answer, StorageFailure> {
    match StorageFailure::from_status(answer.status, answer.retry_after) {
        None => Ok(answer),
        Some(StorageFailure::Failed(_)) => Err(StorageFailure::Failed(format!(
            "The file server answered with status {}.",
            answer.status
        ))),
        Some(failure) => Err(failure),
    }
}

fn gone_is_fine(answer: Answer) -> Result<(), StorageFailure> {
    match accepted(answer) {
        Ok(_) | Err(StorageFailure::NotFound) => Ok(()),
        Err(failure) => Err(failure),
    }
}

fn json<'a, T: Deserialize<'a>>(answer: &'a Answer) -> Result<T, StorageFailure> {
    serde_json::from_slice(&answer.body)
        .map_err(|_| StorageFailure::Failed("The file server's answer couldn't be read.".to_owned()))
}

pub(crate) fn store(name: &str, content: &Content<'_>) -> Result<(), StorageFailure> {
    accepted(Request::new(Method::Put, name).send_content(content)?).map(drop)
}

pub(crate) fn begin(name: &str) -> Result<String, StorageFailure> {
    let answer = accepted(Request::new(Method::Post, name).with("uploads", "").send(&[])?)?;
    json::<Started>(&answer).map(|started| started.upload)
}

pub(crate) fn add(name: &str, upload: &str, part: u32, content: &Content<'_>) -> Result<String, StorageFailure> {
    let request = Request::new(Method::Put, name)
        .with("upload", upload)
        .with("part", &part.to_string());
    accepted(request.send_content(content)?).map(|_| part.to_string())
}

pub(crate) fn finish(name: &str, upload: &str, receipts: &[String]) -> Result<(), StorageFailure> {
    let request = Request::new(Method::Post, name)
        .with("upload", upload)
        .typed("application/json");
    let parts = serde_json::to_vec(receipts).unwrap_or_default();
    accepted(request.send(&parts)?).map(drop)
}

pub(crate) fn give_up(name: &str, upload: &str) -> Result<(), StorageFailure> {
    gone_is_fine(Request::new(Method::Delete, name).with("upload", upload).send(&[])?)
}

pub(crate) fn unfinished(prefix: &str) -> Result<Vec<Upload>, StorageFailure> {
    let request = Request::new(Method::Get, "").with("uploads", "").with("prefix", prefix);
    let answer = accepted(request.send(&[])?)?;
    let found: Uploads = json(&answer)?;
    let open = found.uploads.into_iter().map(|open| Upload {
        name: open.name,
        id: open.upload,
    });
    Ok(open.collect())
}

pub(crate) fn read(name: &str, offset: u64, length: u64, into: &Receiver<'_>) -> Result<(), StorageFailure> {
    accepted(Request::new(Method::Get, name).from(offset, length).receive(into)?).map(drop)
}

pub(crate) fn list(prefix: &str, after: Option<&str>, limit: u32) -> Result<Page, StorageFailure> {
    let mut request = Request::new(Method::Get, "")
        .with("prefix", prefix)
        .with("limit", &limit.to_string());
    if let Some(after) = after {
        request = request.with("after", after);
    }
    let answer = accepted(request.send(&[])?)?;
    let listed: Listed = json(&answer)?;
    let files = listed.files.into_iter().map(|entry| Stored {
        name: entry.name,
        size: entry.size,
        changed: entry.changed,
    });
    Ok(Page {
        files: files.collect(),
        next: listed.next,
    })
}

pub(crate) fn delete(name: &str) -> Result<(), StorageFailure> {
    gone_is_fine(Request::new(Method::Delete, name).send(&[])?)
}
