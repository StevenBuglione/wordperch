use super::{Checked, Finding};
use crate::Plugin;
use crate::backup_storage::{BackupStorage, StorageFailure};
use crate::manifest::BACKUP_STORAGE;
use crate::test_host::{Keeper, ServiceFault, TestHost};

const FOLDER: &str = "wordperch-backups/contract/";
const FILE: &str = "wordperch-backups/contract/copies/a/database";
const WAIT: u32 = 7;

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(BACKUP_STORAGE, problem, fix))
}

fn worked<T>(call: &str, answer: Result<T, StorageFailure>) -> Result<T, Finding> {
    answer.or_else(|failure| {
        wrong(
            &format!("{call} failed: {failure:?}"),
            "Answer this request in the stand-in service of your tests, the way your service does.",
        )
    })
}

fn names<P: Plugin + BackupStorage + Default>(kept: &Keeper<'_, P>, prefix: &str) -> Result<Vec<String>, Finding> {
    let page = worked("list()", kept.list(prefix, None, 100))?;
    Ok(page.files.into_iter().map(|file| file.name).collect())
}

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let manifest = host().manifest();
    if manifest.backup_storage.is_some() && manifest.provides.iter().any(|one| one.contract == BACKUP_STORAGE) {
        return Ok(());
    }
    wrong(
        "plugin.json doesn't say the plugin keeps backups, so WordPerch never offers it",
        r#"Add "provides": [{ "contract": "backup-storage", "version": 1 }] and "backupStorage": { "signs": "S3" } to plugin.json."#,
    )
}

pub fn a_file_comes_back_as_it_was_sent<P: Plugin + BackupStorage + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    let kept = host.backups();
    let bytes: Vec<u8> = (0..=255).cycle().take(1000).collect();
    worked("store()", kept.store(FILE, b"an older file"))?;
    worked("store()", kept.store(FILE, &bytes))?;
    for (offset, length) in [(0, 1000), (0, 10), (990, 10), (500, 1000), (0, 5000)] {
        let read = worked("read()", kept.read(FILE, offset, length))?;
        let from = usize::try_from(offset).unwrap_or(usize::MAX);
        let to = from.saturating_add(usize::try_from(length).unwrap_or(usize::MAX));
        if Some(read.as_slice()) != bytes.get(from..to.min(bytes.len())) {
            return wrong(
                &format!("read() of {length} bytes from {offset} gave other bytes than were stored"),
                "Pass offset and length on with Request::from, and store() the content unchanged.",
            );
        }
    }
    Ok(())
}

pub fn a_list_has_every_file_under_a_name_and_no_other<P: Plugin + BackupStorage + Default>(
    host: fn() -> TestHost<P>,
) -> Checked {
    let host = host();
    let kept = host.backups();
    let mut sent: Vec<String> = (0..7).map(|at| format!("{FOLDER}books/{at}")).collect();
    for name in &sent {
        worked("store()", kept.store(name, name.as_bytes()))?;
    }
    worked(
        "store()",
        kept.store("wordperch-backups/contractor/books/1", b"another"),
    )?;
    let (mut found, mut after) = (Vec::new(), None::<String>);
    for _ in 0..20 {
        let page = worked("list()", kept.list(FOLDER, after.as_deref(), 3))?;
        if page.files.len() > 3 {
            return wrong(
                "list() gave more files than its limit",
                "Pass limit on to your service.",
            );
        }
        let sized = |file: &crate::backup_storage::Stored| {
            u64::try_from(file.name.len()).is_ok_and(|length| length == file.size)
        };
        if !page.files.iter().all(sized) {
            return wrong(
                "list() gave a wrong size",
                "Fill in the size of each file. WordPerch checks a copy by it.",
            );
        }
        found.extend(page.files.into_iter().map(|file| file.name));
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    found.sort();
    sent.sort();
    if found == sent {
        return Ok(());
    }
    wrong(
        &format!("page by page, list() gave {found:?} instead of {sent:?}"),
        "Return every name that starts with the prefix, and the service's own mark in next until the last page.",
    )
}

pub fn parts_become_one_file_only_when_finished<P: Plugin + BackupStorage + Default>(
    host: fn() -> TestHost<P>,
) -> Checked {
    let host = host();
    let kept = host.backups();
    let upload = worked("begin()", kept.begin(FILE))?;
    let mut receipts = Vec::new();
    for (part, bytes) in [(1, &b"first "[..]), (2, b"second "), (3, b"third")] {
        if part == 2 {
            worked("add()", kept.add(FILE, &upload, part, b"cut short"))?;
        }
        receipts.push(worked("add()", kept.add(FILE, &upload, part, bytes))?);
    }
    if !names(&kept, FOLDER)?.is_empty() || kept.read(FILE, 0, 100) != Err(StorageFailure::NotFound) {
        return wrong(
            "a file could be seen before finish()",
            "Send parts to an upload of their own. A cut-off backup must never look finished.",
        );
    }
    worked("finish()", kept.finish(FILE, &upload, &receipts))?;
    if worked("read()", kept.read(FILE, 0, 100))? != b"first second third" {
        return wrong(
            "the parts didn't become the file they were cut from",
            "Join the parts by the numbers and receipts of finish(). A part sent twice counts once.",
        );
    }
    Ok(())
}

pub fn giving_up_leaves_no_parts_and_keeps_finished_files<P: Plugin + BackupStorage + Default>(
    host: fn() -> TestHost<P>,
) -> Checked {
    let host = host();
    let kept = host.backups();
    worked("store()", kept.store(FILE, b"finished"))?;
    let upload = worked("begin()", kept.begin(FILE))?;
    let receipt = worked("add()", kept.add(FILE, &upload, 1, b"part"))?;
    worked("give_up()", kept.give_up(FILE, &upload))?;
    worked("give_up() of an upload that is gone", kept.give_up(FILE, &upload))?;
    let left = worked("unfinished()", kept.unfinished(FOLDER))?;
    if !left.is_empty() || kept.finish(FILE, &upload, &[receipt]).is_ok() {
        return wrong(
            "an upload was still there after give_up()",
            "Delete the upload on the service. Its parts cost the owner money and no list shows them.",
        );
    }
    if worked("read()", kept.read(FILE, 0, 100))? != b"finished" {
        return wrong(
            "give_up() changed the finished file of the same name",
            "Delete only the upload, never the file.",
        );
    }
    Ok(())
}

pub fn a_missing_file_is_told_and_deleting_it_is_fine<P: Plugin + BackupStorage + Default>(
    host: fn() -> TestHost<P>,
) -> Checked {
    let host = host();
    let kept = host.backups();
    if kept.read(FILE, 0, 10) != Err(StorageFailure::NotFound) {
        return wrong(
            "reading a file that isn't there didn't fail with NotFound",
            "Map your service's answer for a missing file to StorageFailure::NotFound.",
        );
    }
    worked("store()", kept.store(FILE, b"here"))?;
    let other = format!("{FILE}-other");
    worked("store()", kept.store(&other, b"here"))?;
    worked("delete()", kept.delete(FILE))?;
    worked("delete() of a file that is gone", kept.delete(FILE))?;
    if names(&kept, FOLDER)? == [other] {
        return Ok(());
    }
    wrong(
        "delete() didn't delete exactly the file it was asked for",
        "Delete the one name you are given.",
    )
}

pub fn a_refusal_keeps_its_meaning<P: Plugin + BackupStorage + Default>(host: fn() -> TestHost<P>) -> Checked {
    let status = |status: u16| ServiceFault::Status {
        status,
        retry_after: Some(WAIT),
        body: String::new(),
    };
    let cases = [
        (status(401), StorageFailure::KeyRefused),
        (status(403), StorageFailure::KeyRefused),
        (status(507), StorageFailure::NoSpace),
        (status(429), StorageFailure::Busy(Some(WAIT))),
        (status(503), StorageFailure::Busy(Some(WAIT))),
        (status(500), StorageFailure::Unreachable),
        (ServiceFault::Unreachable, StorageFailure::Unreachable),
        (ServiceFault::Cut, StorageFailure::Unreachable),
    ];
    for (fault, expected) in cases {
        let host = host().with_service_fault(fault.clone());
        let kept = host.backups();
        let found = [
            kept.store(FILE, b"x").err(),
            kept.begin(FILE).err(),
            kept.add(FILE, "u", 1, b"x").err(),
            kept.finish(FILE, "u", &["r".to_owned()]).err(),
            kept.read(FILE, 0, 1).err(),
            kept.list(FOLDER, None, 10).err(),
            kept.delete(FILE).err(),
        ];
        if let Some(other) = found.into_iter().find(|found| found.as_ref() != Some(&expected)) {
            return wrong(
                &format!("when the service answered {fault:?}, a call gave {other:?} instead of {expected:?}"),
                "Use StorageFailure::from_status, and add the codes your service has of its own.",
            );
        }
    }
    Ok(())
}

#[macro_export]
macro_rules! backup_storage_contract {
    ($host:ident) => {
        $crate::__contract_tests! { backup_storage_contract, "backup-storage", $host, $crate::contract::backup_storage;
            the_manifest_declares_it,
            a_file_comes_back_as_it_was_sent,
            a_list_has_every_file_under_a_name_and_no_other,
            parts_become_one_file_only_when_finished,
            giving_up_leaves_no_parts_and_keeps_finished_files,
            a_missing_file_is_told_and_deleting_it_is_fine,
            a_refusal_keeps_its_meaning,
        }
    };
}
