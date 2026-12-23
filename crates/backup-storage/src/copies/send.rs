use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use wordperch_backup_storage_api::{Job, Last, PART, Problem, Sent, Set, Storage};
use wordperch_crypto::copies::sealed_size;
use wordperch_store::DATABASE_FILE;
use wordperch_store::snapshot::{self, Manifest};

use super::layout::{self, Held};
use super::patient::{Pace, Patient};
use super::pull::{Pulled, looked_over};
use super::push::{Plain, push};
use super::record::{self, Database, Making, Record, book_name};
use super::{Tally, apart, new_id};

struct Book {
    name: String,
    path: PathBuf,
    size: u64,
    sha256: String,
    arrived: bool,
}

struct Plan {
    manifest: Manifest,
    database: PathBuf,
    books: Vec<Book>,
}

impl Plan {
    fn total(&self) -> u64 {
        self.books
            .iter()
            .map(|book| sealed_size(book.size).saturating_mul(if book.arrived { 1 } else { 2 }))
            .fold(sealed_size(self.manifest.bytes).saturating_mul(2), u64::saturating_add)
    }
}

async fn manifest(backup: &Path) -> Result<Manifest, Problem> {
    let backup = backup.to_owned();
    apart(move || snapshot::read_manifest(&backup).map_err(|_| Problem::Unreadable)).await
}

async fn proven(storage: &Patient<'_>, set: &Set, held: &Held) -> Result<BTreeSet<String>, Problem> {
    let mut books = BTreeSet::new();
    for copy in held.records(&set.id) {
        match record::read(storage, set, &copy, held).await {
            Ok(record) => books.append(&mut record.books(set)?),
            Err(Problem::Changed | Problem::NewerCopy) => {}
            Err(problem) => return Err(problem),
        }
    }
    Ok(books)
}

async fn plan(storage: &Patient<'_>, job: &Job<'_>, held: &Held) -> Result<Plan, Problem> {
    let manifest = manifest(job.backup).await?;
    let proven = proven(storage, job.set, held).await?;
    let mut books = Vec::new();
    for original in &manifest.originals {
        let name = book_name(job.set, &original.sha256)?;
        let arrived = held.size(&name) == Some(sealed_size(original.bytes));
        if arrived && proven.contains(&name) {
            continue;
        }
        books.push(Book {
            path: job.backup.join("originals").join(format!("{}.epub", original.sha256)),
            size: original.bytes,
            sha256: original.sha256.clone(),
            name,
            arrived,
        });
    }
    Ok(Plan {
        database: job.backup.join(DATABASE_FILE),
        manifest,
        books,
    })
}

async fn whole(
    storage: &Patient<'_>,
    set: &Set,
    name: &str,
    plain: &Plain<'_>,
    tally: &Tally<'_>,
) -> Result<Pulled, Problem> {
    let pulled = looked_over(storage, &set.key, name, sealed_size(plain.size), tally).await?;
    if pulled.sha256 == plain.sha256 {
        Ok(pulled)
    } else {
        Err(Problem::Changed)
    }
}

async fn send_book(storage: &Patient<'_>, set: &Set, book: &Book, tally: &Tally<'_>) -> Result<(), Problem> {
    let plain = Plain {
        path: &book.path,
        size: book.size,
        sha256: &book.sha256,
    };
    if book.arrived {
        match whole(storage, set, &book.name, &plain, tally).await {
            Err(Problem::Changed) => {}
            ended => return ended.map(|_| ()),
        }
    }
    let identity = push(storage, &set.key, &book.name, &plain, tally).await?;
    let pulled = whole(storage, set, &book.name, &plain, tally).await?;
    if pulled.identity == identity {
        Ok(())
    } else {
        Err(Problem::Changed)
    }
}

async fn send_database(
    storage: &Patient<'_>,
    set: &Set,
    name: &str,
    plan: &Plan,
    tally: &Tally<'_>,
) -> Result<Database, Problem> {
    let content = Plain {
        path: &plan.database,
        size: plan.manifest.bytes,
        sha256: &plan.manifest.sha256,
    };
    let identity = push(storage, &set.key, name, &content, tally).await?;
    let pulled = whole(storage, set, name, &content, tally).await?;
    if pulled.identity != identity {
        return Err(Problem::Changed);
    }
    Ok(Database {
        identity,
        size: sealed_size(content.size),
    })
}

struct Attempt<'a> {
    storage: &'a Patient<'a>,
    job: &'a Job<'a>,
    copy: &'a str,
}

impl Attempt<'_> {
    async fn unrecorded(&self, plan: Plan) -> Result<Record, Problem> {
        let Self { storage, job, copy } = *self;
        let tally = Tally::new(job.watch, plan.total());
        for book in &plan.books {
            send_book(storage, job.set, book, &tally).await?;
        }
        let name = layout::database(&job.set.id, copy);
        let database = match send_database(storage, job.set, &name, &plan, &tally).await {
            Ok(database) => database,
            Err(problem) => {
                let _ = storage.delete(&name).await;
                return Err(problem);
            }
        };
        Ok(Record::new(Making {
            number: job.number,
            made_at: job.made_at,
            sent_at: wordperch_store::now(),
            backup: plan.manifest,
            database,
            keyset: job.keyset,
        }))
    }

    async fn recorded(&self, record: &Record) -> Result<(), Problem> {
        let Self { storage, job, copy } = *self;
        let folder = layout::folder(&job.set.id);
        let held = Held::new(storage.all(&folder).await?);
        if !record.complete(job.set, copy, &held) {
            return Err(Problem::Changed);
        }
        let sealed = record.sealed(job.set, copy)?;
        if sealed.len() > PART {
            return Err(Problem::Failed);
        }
        let name = layout::record(&job.set.id, copy);
        storage.store(&name, sealed).await?;
        let held = Held::new(storage.all(&name).await?);
        let read = record::read(storage, job.set, copy, &held).await?;
        if read == *record { Ok(()) } else { Err(Problem::Changed) }
    }
}

pub async fn send(storage: &dyn Storage, job: Job<'_>, pace: Pace) -> Result<Sent, Problem> {
    let storage = &Patient::new(storage, pace);
    let folder = layout::folder(&job.set.id);
    for upload in storage.unfinished(&folder).await? {
        storage.give_up(&upload).await?;
    }
    let held = Held::new(storage.all(&folder).await?);
    let earlier_gone = job
        .last
        .is_some_and(|last| held.get(&layout::record(&job.set.id, &last.copy)).is_none());
    let plan = plan(storage, &job, &held).await?;
    let copy = new_id().ok_or(Problem::Failed)?;
    let attempt = Attempt {
        storage,
        job: &job,
        copy: &copy,
    };
    let record = attempt.unrecorded(plan).await?;
    attempt.recorded(&record).await?;
    Ok(Sent {
        last: Last {
            number: job.number,
            name: job.name.to_owned(),
            made_at: job.made_at,
            sent_at: record.sent_at,
            bytes: record.bytes(),
            copy,
        },
        earlier_gone,
    })
}
