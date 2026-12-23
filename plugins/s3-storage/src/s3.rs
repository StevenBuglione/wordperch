use wordperch_plugin::backup_storage::{
    Answer, Content, Method, Page, Receiver, Request, StorageFailure, Stored, Upload,
};

use crate::xml;

const MOST_PAGES: usize = 20;
const UNREADABLE: &str = "The storage's answer couldn't be read. Check that the address belongs to S3 storage.";

fn refused(code: &str, answer: &Answer) -> Option<StorageFailure> {
    let said = |words: &str| Some(StorageFailure::Failed(words.to_owned()));
    match code {
        "AccessDenied" | "InvalidAccessKeyId" | "SignatureDoesNotMatch" | "AllAccessDisabled" | "AccountProblem" => {
            Some(StorageFailure::KeyRefused)
        }
        "NoSuchKey" | "NoSuchUpload" => Some(StorageFailure::NotFound),
        "SlowDown" | "ServiceUnavailable" | "TooManyRequests" | "RequestLimitExceeded" | "OperationAborted" => {
            Some(StorageFailure::Busy(answer.retry_after))
        }
        "RequestTimeout" | "InternalError" => Some(StorageFailure::Unreachable),
        "QuotaExceeded" | "InsufficientStorage" | "StorageFull" | "XMinioStorageFull" | "XAmzQuotaExceeded" => {
            Some(StorageFailure::NoSpace)
        }
        "NoSuchBucket" => said("The storage has no bucket of that name."),
        "AuthorizationHeaderMalformed" | "PermanentRedirect" | "IllegalLocationConstraintException" => {
            said("The bucket is in another region. Check the region.")
        }
        "RequestTimeTooSkewed" => said("The server's clock is wrong, so the storage refused the request."),
        _ => None,
    }
}

fn accepted(answer: Answer) -> Result<Answer, StorageFailure> {
    if let Some(failure) = answer.code.as_deref().and_then(|code| refused(code, &answer)) {
        return Err(failure);
    }
    match StorageFailure::from_status(answer.status, answer.retry_after) {
        None => Ok(answer),
        Some(StorageFailure::Failed(_)) => Err(StorageFailure::Failed(match &answer.code {
            Some(code) => format!("The storage refused the request ({code})."),
            None => format!("The storage answered with status {}.", answer.status),
        })),
        Some(failure) => Err(failure),
    }
}

fn gone_is_fine(answer: Answer) -> Result<(), StorageFailure> {
    match accepted(answer) {
        Ok(_) | Err(StorageFailure::NotFound) => Ok(()),
        Err(failure) => Err(failure),
    }
}

fn document(answer: &Answer) -> Result<&str, StorageFailure> {
    core::str::from_utf8(&answer.body).map_err(|_| unreadable())
}

fn unreadable() -> StorageFailure {
    StorageFailure::Failed(UNREADABLE.to_owned())
}

pub(crate) fn store(name: &str, content: &Content<'_>) -> Result<(), StorageFailure> {
    accepted(Request::new(Method::Put, name).send_content(content)?).map(drop)
}

pub(crate) fn begin(name: &str) -> Result<String, StorageFailure> {
    let answer = accepted(Request::new(Method::Post, name).with("uploads", "").send(&[])?)?;
    xml::text(document(&answer)?, "UploadId").ok_or_else(unreadable)
}

pub(crate) fn add(name: &str, upload: &str, part: u32, content: &Content<'_>) -> Result<String, StorageFailure> {
    let request = Request::new(Method::Put, name)
        .with("partNumber", &part.to_string())
        .with("uploadId", upload);
    accepted(request.send_content(content)?)?.tag.ok_or_else(unreadable)
}

pub(crate) fn finish(name: &str, upload: &str, receipts: &[String]) -> Result<(), StorageFailure> {
    let parts: Vec<String> = (1..)
        .zip(receipts)
        .map(|(number, receipt): (u32, &String)| {
            let receipt = xml::escaped(receipt);
            format!("<Part><PartNumber>{number}</PartNumber><ETag>{receipt}</ETag></Part>")
        })
        .collect();
    let parts = parts.concat();
    let list = format!(
        "<CompleteMultipartUpload xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">{parts}</CompleteMultipartUpload>"
    );
    let request = Request::new(Method::Post, name)
        .with("uploadId", upload)
        .typed("application/xml");
    let answer = accepted(request.send(list.as_bytes())?)?;
    let said = document(&answer)?;
    if said.contains("<CompleteMultipartUploadResult") && !said.contains("<Error>") {
        return Ok(());
    }
    let failure = xml::text(said, "Code").and_then(|code| refused(&code, &answer));
    Err(failure.unwrap_or(StorageFailure::Unreachable))
}

pub(crate) fn give_up(name: &str, upload: &str) -> Result<(), StorageFailure> {
    gone_is_fine(Request::new(Method::Delete, name).with("uploadId", upload).send(&[])?)
}

pub(crate) fn unfinished(prefix: &str) -> Result<Vec<Upload>, StorageFailure> {
    let mut found = Vec::new();
    let mut after: Option<(String, String)> = None;
    for _ in 0..MOST_PAGES {
        let mut request = Request::new(Method::Get, "").with("prefix", prefix).with("uploads", "");
        if let Some((name, upload)) = &after {
            request = request.with("key-marker", name).with("upload-id-marker", upload);
        }
        let answer = request.send(&[])?;
        if answer.status == 501 || answer.code.as_deref() == Some("NotImplemented") {
            return Ok(found);
        }
        let answer = accepted(answer)?;
        let page = document(&answer)?;
        if !page.contains("<ListMultipartUploadsResult") {
            return Err(unreadable());
        }
        found.extend(xml::every(page, "Upload").into_iter().filter_map(|open| {
            Some(Upload {
                name: xml::text(open, "Key")?,
                id: xml::text(open, "UploadId")?,
            })
        }));
        let next = xml::text(page, "NextKeyMarker").zip(xml::text(page, "NextUploadIdMarker"));
        if xml::text(page, "IsTruncated").as_deref() != Some("true") || next == after {
            break;
        }
        after = next;
    }
    Ok(found)
}

pub(crate) fn read(name: &str, offset: u64, length: u64, into: &Receiver<'_>) -> Result<(), StorageFailure> {
    let answer = accepted(Request::new(Method::Get, name).from(offset, length).receive(into)?)?;
    if answer.status == 206 || offset == 0 {
        return Ok(());
    }
    Err(StorageFailure::Failed(
        "The storage can't send a part of a file.".to_owned(),
    ))
}

pub(crate) fn list(prefix: &str, after: Option<&str>, limit: u32) -> Result<Page, StorageFailure> {
    let mut request = Request::new(Method::Get, "")
        .with("list-type", "2")
        .with("max-keys", &limit.to_string())
        .with("prefix", prefix);
    if let Some(after) = after {
        request = request.with("continuation-token", after);
    }
    let answer = accepted(request.send(&[])?)?;
    let page = document(&answer)?;
    if !page.contains("<ListBucketResult") {
        return Err(unreadable());
    }
    let files: Option<Vec<Stored>> = xml::every(page, "Contents")
        .into_iter()
        .map(|entry| {
            Some(Stored {
                name: xml::text(entry, "Key")?,
                size: xml::text(entry, "Size")?.parse().ok()?,
                changed: xml::text(entry, "LastModified").as_deref().and_then(xml::seconds),
            })
        })
        .collect();
    let more = xml::text(page, "IsTruncated").as_deref() == Some("true");
    let next = xml::text(page, "NextContinuationToken");
    if more && next.is_none() {
        return Err(unreadable());
    }
    Ok(Page {
        files: files.ok_or_else(unreadable)?,
        next: next.filter(|_| more),
    })
}

pub(crate) fn delete(name: &str) -> Result<(), StorageFailure> {
    gone_is_fine(Request::new(Method::Delete, name).send(&[])?)
}
