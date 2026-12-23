use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension as _, Transaction, params};
use serde_json::{Map, Value};
use wordperch_signals::hub::{self, Forget};
use wordperch_signals::metric::{self, Histogram, Sample};
use wordperch_signals::record::{Field, Level, Record};
use wordperch_telemetry_api::{Batch, Erase, FILE, Gauges, Held, Named, Problem, Records, Taken, Timing};

use crate::{file, otlp, words};

pub(crate) const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;
const EVERYDAY_AGE: i64 = 14 * DAY;
const DEVELOPMENT_AGE: i64 = 3 * DAY;
const EVERYDAY_BYTES: i64 = 16 * 1024 * 1024;
const DEVELOPMENT_BYTES: i64 = 64 * 1024 * 1024;
const PAGES: i64 = 40 * 1024;
const LEAST_FREE: u64 = 512 * 1024 * 1024;
const DEVICE_DAILY: u32 = 5_000;
const TIMINGS: i64 = 200_000;
const SCHEMA: i64 = 2;

const EVERYDAY: i64 = 0;
const DEVELOPMENT: i64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum RecordsError {
    #[error("the diagnostics file: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("the diagnostics file: {0}")]
    File(#[from] std::io::Error),
}

type Result<T> = std::result::Result<T, RecordsError>;

#[derive(Debug)]
struct Writer {
    db: Connection,
    paused: bool,
}

#[derive(Debug)]
pub struct Kept {
    path: PathBuf,
    version: String,
    writer: Mutex<Writer>,
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch(
        "PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL; PRAGMA secure_delete=ON;
         PRAGMA journal_size_limit=4194304; PRAGMA cache_size=-1024;",
    )?;
    db.pragma_update(None, "synchronous", "NORMAL")?;
    db.pragma_update(None, "max_page_count", PAGES)?;
    Ok(db)
}

fn prepared(path: &Path) -> rusqlite::Result<Connection> {
    let mut db = connect(path)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == 0 {
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("../schema.sql"))?;
        tx.pragma_update(None, "user_version", SCHEMA)?;
        tx.commit()?;
        return Ok(db);
    }
    let intact: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if version != SCHEMA || intact != "ok" {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(db)
}

fn private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt as _;
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map(drop)
}

fn in_use(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

fn discard(path: &Path) {
    for end in ["", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(end);
        drop(fs::remove_file(PathBuf::from(name)));
    }
}

pub(crate) fn value(field: &Field) -> Value {
    match field {
        Field::Label(label) => label.as_str().into(),
        Field::Name(name) => name.as_str().into(),
        Field::Number(number) => (*number).into(),
        Field::Flag(flag) => (*flag).into(),
        Field::Id(id) => id.as_str().into(),
        Field::Stack(stack) => stack.text().into(),
        Field::Content(content) => content.as_str().into(),
    }
}

fn millis(took: Duration) -> i64 {
    i64::try_from(took.as_millis()).unwrap_or(i64::MAX)
}

fn micros(took: Duration) -> i64 {
    i64::try_from(took.as_micros()).unwrap_or(i64::MAX)
}

fn insert(tx: &Transaction<'_>, record: &Record) -> rusqlite::Result<()> {
    let (level, reader) = match record.level() {
        Level::Everyday => (EVERYDAY, record.reporter().map(|from| &*from.reader)),
        Level::Development { reader } => (DEVELOPMENT, Some(&**reader)),
    };
    let fields: Map<String, Value> = record
        .fields()
        .iter()
        .map(|(name, field)| (name.as_str().to_owned(), value(field)))
        .collect();
    let fields = Value::Object(fields).to_string();
    let trouble = if level == EVERYDAY {
        words::trouble(record)
    } else {
        words::Trouble::default()
    };
    let (trace, span, parent) = record.trace();
    let bytes = i64::try_from(fields.len()).unwrap_or(i64::MAX).saturating_add(260);
    tx.prepare_cached(
        "INSERT INTO record(level, at, kind, severity, took, trace, span, parent, reader, device, thread, trouble,
                            what, reason, fields, bytes, book)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
    )?
    .execute(params![
        level,
        record.at(),
        record.kind().as_str(),
        record.shown_severity().as_str(),
        record.took().map(millis),
        trace.map(|id| id.to_string()),
        span.map(|id| id.to_string()),
        parent.map(|id| id.to_string()),
        reader,
        record.reporter().map(|from| &*from.device),
        record.thread(),
        trouble.happened,
        trouble.what,
        trouble.reason,
        fields,
        bytes,
        record.book(),
    ])?;
    Ok(())
}

fn cells(held: Option<String>, values: &Histogram) -> String {
    let held = held.unwrap_or_default();
    let mut old = held.split(',').map(|cell| cell.parse::<u64>().unwrap_or_default());
    let sums: Vec<String> = values
        .cells
        .iter()
        .map(|cell| cell.saturating_add(old.next().unwrap_or_default()).to_string())
        .collect();
    sums.join(",")
}

fn add(tx: &Transaction<'_>, hour: i64, sample: &Sample) -> rusqlite::Result<()> {
    let (metric, what, result) = (sample.metric.as_str(), sample.what.as_str(), sample.result.as_str());
    let held = tx
        .prepare_cached("SELECT cells FROM timing WHERE hour=? AND metric=? AND what=? AND result=?")?
        .query_row(params![hour, metric, what, result], |row| row.get(0))
        .optional()?;
    tx.prepare_cached(
        "INSERT INTO timing(hour, metric, what, result, count, micros, longest, cells)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT DO UPDATE SET count=count+excluded.count, micros=micros+excluded.micros,
             longest=max(longest, excluded.longest), cells=excluded.cells",
    )?
    .execute(params![
        hour,
        metric,
        what,
        result,
        i64::try_from(sample.values.count).unwrap_or(i64::MAX),
        micros(sample.values.sum),
        micros(sample.values.longest),
        cells(held, &sample.values),
    ])?;
    Ok(())
}

fn gauge(tx: &Transaction<'_>, hour: i64, name: &str, latest: i64) -> rusqlite::Result<()> {
    tx.prepare_cached(
        "INSERT INTO gauge(hour, name, latest, highest) VALUES(?1, ?2, ?3, ?3)
         ON CONFLICT DO UPDATE SET latest=excluded.latest, highest=max(highest, excluded.highest)",
    )?
    .execute(params![hour, name, latest])?;
    Ok(())
}

fn memory() -> Option<i64> {
    let pages: i64 = fs::read_to_string("/proc/self/statm")
        .ok()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    pages.checked_mul(4096)
}

pub(crate) fn measured(gauges: Gauges, lost: u64) -> Vec<(&'static str, i64)> {
    let whole = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
    [
        ("process.memory.usage", memory()),
        ("wordperch.job.queued", gauges.queued.map(i64::from)),
        ("system.filesystem.free", gauges.free.map(whole)),
        ("wordperch.records.dropped", (lost > 0).then(|| whole(lost))),
    ]
    .into_iter()
    .filter_map(|(name, value)| Some((name, value?)))
    .collect()
}

fn alphanumeric(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

const LEAST_MENTION: usize = 12;

fn mentions(tx: &Transaction<'_>, reader: &str, texts: &[String]) -> rusqlite::Result<()> {
    let mut sought: Vec<String> = texts.iter().map(|text| alphanumeric(text)).collect();
    sought.retain(|text| text.chars().count() >= LEAST_MENTION);
    sought.sort_unstable();
    sought.dedup();
    if sought.is_empty() {
        return Ok(());
    }
    let mut found = Vec::new();
    let mut rows = tx.prepare_cached("SELECT id, trace, fields FROM record WHERE level=1 AND reader=?")?;
    let mut rows = rows.query([reader])?;
    while let Some(row) = rows.next()? {
        let fields: String = row.get(2)?;
        let plain = fields.replace("\\\\n", " ").replace("\\n", " ");
        let plain = alphanumeric(&plain);
        if sought.iter().any(|text| plain.contains(text)) {
            found.push((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?));
        }
    }
    for (id, trace) in found {
        tx.prepare_cached("DELETE FROM record WHERE level=1 AND reader=?1 AND (id=?2 OR trace=?3)")?
            .execute(params![reader, id, trace])?;
    }
    Ok(())
}

fn forget(tx: &Transaction<'_>, what: &Forget) -> rusqlite::Result<()> {
    match what {
        Forget::Reader(reader) => {
            tx.execute("DELETE FROM record WHERE reader=?", [reader])?;
        }
        Forget::Thread { reader, thread } => {
            tx.execute(
                "DELETE FROM record WHERE level=1 AND reader=?1 AND (thread=?2 OR trace IN
                    (SELECT trace FROM record WHERE level=1 AND reader=?1 AND thread=?2))",
                [reader, thread],
            )?;
        }
        Forget::Mention { reader, texts } => mentions(tx, reader, texts)?,
        Forget::Book { reader, book } => {
            tx.execute(
                "DELETE FROM record WHERE level=1 AND reader=?1 AND (book=?2 OR trace IN
                    (SELECT trace FROM record WHERE level=1 AND reader=?1 AND book=?2))",
                [reader, book],
            )?;
            mentions(tx, reader, std::slice::from_ref(book))?;
        }
    }
    Ok(())
}

fn weigh(tx: &Connection, level: i64) -> rusqlite::Result<i64> {
    tx.prepare_cached("SELECT coalesce(sum(bytes), 0) FROM record WHERE level=?")?
        .query_row([level], |row| row.get(0))
}

fn trim(tx: &Transaction<'_>, level: i64, most: i64) -> rusqlite::Result<()> {
    let mut held = weigh(tx, level)?;
    while held > most {
        let removed: i64 = tx
            .prepare_cached(
                "SELECT coalesce(sum(bytes), 0) FROM (SELECT bytes FROM record WHERE level=?1 AND reader IS
                (SELECT reader FROM record WHERE level=?1 GROUP BY reader ORDER BY sum(bytes) DESC LIMIT 1)
                ORDER BY id LIMIT 200)",
            )?
            .query_row([level], |row| row.get(0))?;
        let deleted = tx
            .prepare_cached(
                "DELETE FROM record WHERE id IN (SELECT id FROM record WHERE level=?1 AND reader IS
                (SELECT reader FROM record WHERE level=?1 GROUP BY reader ORDER BY sum(bytes) DESC LIMIT 1)
                ORDER BY id LIMIT 200)",
            )?
            .execute([level])?;
        if deleted == 0 {
            break;
        }
        held = held.saturating_sub(removed);
    }
    Ok(())
}

impl Kept {
    fn writer(&self) -> MutexGuard<'_, Writer> {
        self.writer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn reading(&self) -> Result<Connection> {
        let db = Connection::open_with_flags(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.busy_timeout(Duration::from_secs(2))?;
        Ok(db)
    }

    fn settle(db: &Connection) -> rusqlite::Result<()> {
        let mut vacuum = db.prepare("PRAGMA incremental_vacuum")?;
        let mut pages = vacuum.query([])?;
        while pages.next()?.is_some() {}
        db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
    }
}

impl Records for Kept {
    type Error = RecordsError;

    fn open(folder: &Path, version: &str) -> Result<Self> {
        fs::create_dir_all(folder)?;
        let path = folder.join(FILE);
        private(&path)?;
        let db = match prepared(&path) {
            Err(error) if !in_use(&error) => {
                discard(&path);
                private(&path)?;
                prepared(&path)?
            }
            other => other?,
        };
        Ok(Self {
            path,
            version: version.to_owned(),
            writer: Mutex::new(Writer { db, paused: false }),
        })
    }

    fn collect(&self, now: i64, gauges: Gauges) -> Result<Option<Batch>> {
        let drained = hub::drain();
        let samples = metric::take();
        let measured = measured(gauges, drained.lost);
        let batch = hub::exporting().then(|| otlp::batch(&self.version, now, &drained.records, &samples, &measured));
        let mut writer = self.writer();
        if let Some(free) = gauges.free {
            writer.paused = free < LEAST_FREE;
        }
        let paused = writer.paused;
        let forgot = !drained.forgets.is_empty();
        let tx = writer.db.transaction()?;
        if paused {
            tx.execute("DELETE FROM record WHERE level=1", [])?;
        } else {
            for record in drained.records.iter().filter(|record| record.stored()) {
                insert(&tx, record)?;
            }
            let hour = now / HOUR;
            for sample in &samples {
                add(&tx, hour, sample)?;
            }
            for (name, latest) in measured {
                gauge(&tx, hour, name, latest)?;
            }
            trim(&tx, EVERYDAY, EVERYDAY_BYTES)?;
            trim(&tx, DEVELOPMENT, DEVELOPMENT_BYTES)?;
        }
        for what in &drained.forgets {
            forget(&tx, what)?;
        }
        tx.commit()?;
        if forgot || paused {
            Self::settle(&writer.db)?;
        }
        Ok(batch)
    }

    fn sweep(&self, now: i64) -> Result<()> {
        let mut writer = self.writer();
        let tx = writer.db.transaction()?;
        for (level, age) in [(EVERYDAY, EVERYDAY_AGE), (DEVELOPMENT, DEVELOPMENT_AGE)] {
            tx.execute("DELETE FROM record WHERE level=? AND at<?", params![level, now - age])?;
        }
        let oldest = (now - EVERYDAY_AGE) / HOUR;
        tx.execute("DELETE FROM timing WHERE hour<?", [oldest])?;
        tx.execute("DELETE FROM gauge WHERE hour<?", [oldest])?;
        tx.execute("DELETE FROM batch WHERE at<?", [now - EVERYDAY_AGE])?;
        let rows: i64 = tx.query_row("SELECT count(*) FROM timing", [], |row| row.get(0))?;
        if rows > TIMINGS {
            tx.execute("DELETE FROM timing WHERE hour<=(SELECT min(hour) FROM timing) + 24", [])?;
        }
        tx.commit()?;
        Self::settle(&writer.db)?;
        Ok(())
    }

    fn take(&self, device: &str, batch: &str, entries: u32, now: i64) -> Result<Taken> {
        let mut writer = self.writer();
        if writer.paused {
            return Ok(Taken::Paused);
        }
        let tx = writer.db.transaction()?;
        let known = tx
            .prepare_cached("SELECT 1 FROM batch WHERE device=? AND id=?")?
            .exists([device, batch])?;
        if known {
            return Ok(Taken::Again);
        }
        let today: i64 = tx.query_row(
            "SELECT coalesce(sum(entries), 0) FROM batch WHERE device=? AND at>?",
            params![device, now - DAY],
            |row| row.get(0),
        )?;
        if today.saturating_add(entries.into()) > DEVICE_DAILY.into() {
            return Ok(Taken::Full);
        }
        tx.execute(
            "INSERT INTO batch(device, id, at, entries) VALUES(?, ?, ?, ?)",
            params![device, batch, now, entries.max(10)],
        )?;
        tx.commit()?;
        Ok(Taken::New)
    }

    fn problems(&self, reader: Option<&str>, limit: u32) -> Result<Vec<Problem>> {
        let db = self.reading()?;
        let mut found = db.prepare(
            "SELECT kind, what, reason, max(severity), count(*), min(at), max(at), reader, device FROM record
             WHERE trouble=1 AND (?1 IS NULL OR reader=?1)
             GROUP BY kind, what, reason, reader, device ORDER BY max(at) DESC LIMIT ?2",
        )?;
        let rows = found.query_map(params![reader, limit], |row| {
            let (kind, what, reason): (String, Option<String>, Option<String>) =
                (row.get(0)?, row.get(1)?, row.get(2)?);
            let severity: String = row.get(3)?;
            Ok(Problem {
                text: words::told((&kind, &severity), what.as_deref(), reason.as_deref()),
                kind,
                what,
                reason,
                severity,
                count: row.get(4)?,
                first: row.get(5)?,
                last: row.get(6)?,
                reader: row.get(7)?,
                device: row.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn timings(&self) -> Result<Vec<Timing>> {
        let db = self.reading()?;
        let mut found = db.prepare(
            "SELECT metric, what, sum(count), sum(CASE WHEN result IN ('5xx', 'failed') THEN count ELSE 0 END),
                 sum(micros) / sum(count) / 1000, max(longest) / 1000
             FROM timing GROUP BY metric, what ORDER BY sum(micros) DESC LIMIT 200",
        )?;
        let whole = |value: i64| u64::try_from(value).unwrap_or_default();
        let rows = found.query_map([], |row| {
            Ok(Timing {
                metric: row.get(0)?,
                what: row.get(1)?,
                count: whole(row.get(2)?),
                failed: whole(row.get(3)?),
                average_ms: whole(row.get(4)?),
                longest_ms: whole(row.get(5)?),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn held(&self, reader: Option<&str>) -> Result<Held> {
        let paused = self.writer().paused;
        let db = self.reading()?;
        let whole = |value: i64| u64::try_from(value).unwrap_or_default();
        let held = db.query_row(
            "SELECT coalesce(sum(level=0), 0), coalesce(sum(level=1), 0), coalesce(sum(bytes), 0), min(at)
             FROM record WHERE ?1 IS NULL OR reader=?1",
            [reader],
            |row| {
                Ok(Held {
                    everyday: whole(row.get(0)?),
                    development: whole(row.get(1)?),
                    bytes: whole(row.get(2)?),
                    oldest: row.get(3)?,
                    paused,
                })
            },
        )?;
        Ok(held)
    }

    fn named(&self) -> Result<Named> {
        let db = self.reading()?;
        let mut readers = db.prepare("SELECT DISTINCT reader FROM record WHERE reader IS NOT NULL")?;
        let mut threads =
            db.prepare("SELECT DISTINCT reader, thread FROM record WHERE reader IS NOT NULL AND thread IS NOT NULL")?;
        Ok(Named {
            readers: readers
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?,
            threads: threads
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?,
        })
    }

    fn erase(&self, what: Erase<'_>) -> Result<()> {
        drop(self.collect(
            wordperch_signals::record::now(),
            Gauges {
                free: None,
                queued: None,
            },
        )?);
        let mut writer = self.writer();
        let tx = writer.db.transaction()?;
        match what {
            Erase::Everything => {
                tx.execute_batch("DELETE FROM record; DELETE FROM timing; DELETE FROM gauge;")?;
            }
            Erase::Reader(reader) => {
                tx.execute("DELETE FROM record WHERE reader=?", [reader])?;
            }
            Erase::Development(reader) => {
                tx.execute("DELETE FROM record WHERE level=1 AND reader=?", [reader])?;
            }
        }
        tx.commit()?;
        Self::settle(&writer.db)?;
        Ok(())
    }

    fn file(&self, content_of: Option<&str>, only: Option<&str>, out: &mut dyn Write) -> Result<()> {
        file::write(&self.reading()?, &self.version, content_of, only, out)
    }
}

#[cfg(test)]
mod tests;
