//! The command lines Kotlin's `main` answered (`Main.kt` `run`), in Rust (M10 slice S2a): `admin claim|recover|
//! init-key`, `backup create|create-with-originals|verify|restore`, with `relay` (S2c), `agents check` (S2d) and
//! `backup export-since|import-writes` (S2b).
//!
//! Each command line is matched as Kotlin matches it: the exact words and number of arguments, nothing else. Each
//! reads only what its command needs: the state and assets folders ([`wordperch_store::Folders`]) and, for
//! `init-key`, `WORDPERCH_KEY_FILE`. None needs the server's settings. A command that uses the database creates and
//! migrates it first, as Kotlin's lazy `store` did; `backup verify`, `restore` and `export-since` never migrate it,
//! and an unknown command line answers Kotlin's usage without touching anything.
//!
//! The answer is what Kotlin printed on standard output: one line of compact JSON for a backup, the code for a claim
//! or recovery, nothing for a new key. A failure prints "WordPerch could not start or run the command: " and the
//! reason on standard error and exits with 1. The reasons are Kotlin's for every check it makes itself; a file
//! system or SQLite failure names the operating system's or SQLite's error, as Java's exceptions did in their own
//! words.

use std::ffi::OsString;
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use wordperch_store::snapshot::{self, SnapshotError};
use wordperch_store::{DATABASE_FILE, Folders, Store};

/// Kotlin's answer to a command line it doesn't know.
pub(crate) const USAGE: &str = "Usage: wordperch [relay|admin claim|admin recover|admin init-key|agents check|\
backup create <directory>|backup create-with-originals <directory>|backup verify <directory>|\
backup restore <snapshot> <new-state-directory>|backup export-since <snapshot> <writes.json>|\
backup import-writes <writes.json>]";

/// A command line, as Kotlin's `run` tells them apart.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Verify(PathBuf),
    Restore(PathBuf, PathBuf),
    Relay,
    Create(PathBuf),
    CreateWithOriginals(PathBuf),
    Claim,
    Recover,
    InitKey,
    AgentsCheck,
    ExportSince(PathBuf, PathBuf),
    ImportWrites(PathBuf),
    Usage,
}

impl Line {
    pub(crate) fn parse(args: &[OsString]) -> Self {
        let words: Vec<&str> = args.iter().map(|a| a.to_str().unwrap_or("\u{0}")).collect();
        let path = |i: usize| PathBuf::from(&args[i]);
        match words.as_slice() {
            ["backup", "verify", _] => Self::Verify(path(2)),
            ["backup", "restore", _, _] => Self::Restore(path(2), path(3)),
            ["relay"] => Self::Relay,
            ["backup", "export-since", _, _] => Self::ExportSince(path(2), path(3)),
            ["backup", "import-writes", _] => Self::ImportWrites(path(2)),
            ["backup", "create", _] => Self::Create(path(2)),
            ["backup", "create-with-originals", _] => Self::CreateWithOriginals(path(2)),
            ["admin", "claim"] => Self::Claim,
            ["admin", "recover"] => Self::Recover,
            ["admin", "init-key"] => Self::InitKey,
            ["agents", "check"] => Self::AgentsCheck,
            _ => Self::Usage,
        }
    }
}

/// Runs a command line and ends the process with its answer.
pub(crate) fn run(line: Line) -> ! {
    let answer = match line {
        Line::Relay => crate::relay::command(),
        Line::AgentsCheck => agents_check(),
        Line::ExportSince(snapshot, target) => export_since(&snapshot, &target),
        Line::ImportWrites(file) => import_writes(&file),
        Line::Usage => Err(USAGE.to_owned()),
        Line::Verify(source) => snapshot::verify(&source).map(|m| Some(m.to_line())).map_err(said),
        Line::Restore(source, target) => snapshot::restore(&source, &target, wordperch_store::migrations())
            .map(|m| Some(m.to_line()))
            .map_err(said),
        Line::Create(target) => backup(&target, false),
        Line::CreateWithOriginals(target) => backup(&target, true),
        Line::Claim => issue(false),
        Line::Recover => issue(true),
        Line::InitKey => init_key(std::env::var_os("WORDPERCH_KEY_FILE")).map(|()| None),
    };
    finish(answer)
}

/// Prints the answer, or the failure as Kotlin's `main` prints it, and exits.
#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the command's answer and its failure, as Kotlin prints them"
)]
fn finish(answer: Result<Option<String>, String>) -> ! {
    match answer {
        Ok(line) => {
            if let Some(line) = line {
                println!("{line}");
            }
            std::process::exit(0)
        }
        Err(problem) => {
            eprintln!("WordPerch could not start or run the command: {problem}");
            std::process::exit(1)
        }
    }
}

/// `wordperch agents check` (#208): which listed AI providers this host can offer, as one JSON line, with its
/// progress on standard error.
#[expect(clippy::print_stderr, reason = "the check's progress, as Kotlin prints it")]
fn agents_check() -> Result<Option<String>, String> {
    let check = wordperch_intelligence::providers::check::Check::system();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(check.run(&|line| eprintln!("{line}")))
        .map(Some)
}

/// The database, created and migrated as Kotlin's `Store` did before any command that uses it.
fn store() -> Result<(Store, Folders), String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    wordperch_store::migrate(&folders.state, &folders.assets).map_err(|e| e.to_string())?;
    let store = Store::open(folders.state.join(DATABASE_FILE)).map_err(|e| e.to_string())?;
    Ok((store, folders))
}

/// `backup create` and `backup create-with-originals`: a verified snapshot in a new folder, with the originals of
/// the assets folder for the second.
fn backup(target: &Path, originals: bool) -> Result<Option<String>, String> {
    let (store, folders) = store()?;
    let assets = originals.then_some(folders.assets.as_path());
    let manifest = snapshot::write(&store, target, assets, &mut |_, _| true, &|| {
        let (seconds, nanos) = now();
        // The JVM's clock counts microseconds.
        wordperch_domain::java::instant_at(seconds, nanos / 1_000 * 1_000)
    })
    .map_err(said)?;
    Ok(Some(manifest.to_line()))
}

/// `backup export-since`: the reader writes since a snapshot, read from the server's database without migrating it
/// (`wordperch_store::writes`).
fn export_since(snapshot: &Path, target: &Path) -> Result<Option<String>, String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    let writes = wordperch_store::writes::export_since(&folders.state, snapshot, target, &|| {
        // `exportedAt` as the Kotlin server wrote it on this workstation's JDK 17: nanoseconds.
        let (seconds, nanos) = now();
        wordperch_domain::java::instant_at(seconds, nanos)
    })
    .map_err(|e| e.to_string())?;
    Ok(Some(writes.summary()))
}

/// `backup import-writes`: replays a writes file on the migrated database, in one transaction.
fn import_writes(file: &Path) -> Result<Option<String>, String> {
    let (store, _) = store()?;
    let imported = wordperch_store::writes::import_writes(&store, file).map_err(|e| e.to_string())?;
    Ok(Some(imported.to_json()))
}

fn now() -> (i64, u32) {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (i64::try_from(at.as_secs()).unwrap_or(i64::MAX), at.subsec_nanos())
}

/// `admin claim` and `admin recover`: a new one-time code for the owner's first sign-in or recovery.
fn issue(recovery: bool) -> Result<Option<String>, String> {
    let (store, _) = store()?;
    store
        .write(|tx| wordperch_accounts::owner::issue(tx, recovery, wordperch_accounts::now()))
        .map(Some)
        .map_err(|e| e.to_string())
}

/// `admin init-key`: a new installation key (a Tink AES-256-GCM keyset) in a new owner-only file. It never replaces
/// a file and never opens the database. Without `WORDPERCH_KEY_FILE`, Kotlin's `requireNotNull` message.
fn init_key(file: Option<OsString>) -> Result<(), String> {
    let path = PathBuf::from(file.ok_or("Required value was null.")?);
    let keyset = wordperch_crypto::tink::Keyset::generate().map_err(|e| e.to_string())?;
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| io::Write::write_all(&mut file, &keyset.to_bytes()));
    written.map_err(|error| file_error(&path, &error))
}

/// A file failure in the words of Java's `FileSystemException`: the path alone when it exists, is missing or isn't
/// allowed, otherwise the path and the system's reason.
fn file_error(path: &Path, error: &io::Error) -> String {
    let path = path.display();
    match error.kind() {
        io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied => path.to_string(),
        _ => {
            let reason = error.to_string();
            let reason = reason.split(" (os error").next().unwrap_or_default();
            format!("{path}: {reason}")
        }
    }
}

/// A snapshot's failure as the command reports it: Kotlin's own message for every check.
fn said(error: SnapshotError) -> String {
    match error {
        SnapshotError::Check(message) => message.to_owned(),
        SnapshotError::Schema(error) => error.to_string(),
        SnapshotError::Io(error) => error.to_string(),
        SnapshotError::Sqlite(message) => message,
        SnapshotError::Stopped => "the snapshot was stopped".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(words: &[&str]) -> Line {
        Line::parse(&words.iter().map(OsString::from).collect::<Vec<_>>())
    }

    /// Only Kotlin's exact command lines run; anything else, a near miss or an extra word, is its usage.
    #[test]
    fn command_lines_are_matched_as_kotlin_matches_them() {
        assert_eq!(line(&["backup", "verify", "s"]), Line::Verify("s".into()));
        assert_eq!(
            line(&["backup", "restore", "s", "t"]),
            Line::Restore("s".into(), "t".into())
        );
        assert_eq!(line(&["backup", "create", "s"]), Line::Create("s".into()));
        assert_eq!(
            line(&["backup", "create-with-originals", "s"]),
            Line::CreateWithOriginals("s".into())
        );
        assert_eq!(line(&["admin", "claim"]), Line::Claim);
        assert_eq!(line(&["admin", "recover"]), Line::Recover);
        assert_eq!(line(&["admin", "init-key"]), Line::InitKey);
        assert_eq!(line(&["agents", "check"]), Line::AgentsCheck);
        assert_eq!(line(&["relay"]), Line::Relay);
        assert_eq!(
            line(&["backup", "export-since", "s", "w"]),
            Line::ExportSince("s".into(), "w".into())
        );
        assert_eq!(line(&["backup", "import-writes", "w"]), Line::ImportWrites("w".into()));
        for other in [
            &["backup"][..],
            &["backup", "unknown", "s"],
            &["backup", "verify"],
            &["backup", "verify", "s", "t"],
            &["backup", "restore", "s"],
            &["backup", "create", "s", "t"],
            &["backup", "export-since", "s"],
            &["backup", "export-since", "s", "w", "x"],
            &["backup", "import-writes"],
            &["backup", "import-writes", "w", "x"],
            &["backup", "Import-writes", "w"],
            &["admin"],
            &["admin", "claim", "now"],
            &["admin", "Claim"],
            &["agents", "check", "now"],
            &["relay", "now"],
            &["help"],
            &[""],
        ] {
            assert_eq!(line(other), Line::Usage, "{other:?}");
        }
    }

    /// Java's `FileSystemException` messages: the bare path for the three common failures.
    #[test]
    fn file_failures_read_as_java_reports_them() {
        let path = Path::new("/x/key");
        assert_eq!(
            file_error(path, &io::Error::from(io::ErrorKind::AlreadyExists)),
            "/x/key"
        );
        assert_eq!(file_error(path, &io::Error::from_raw_os_error(2)), "/x/key");
        assert_eq!(
            file_error(path, &io::Error::from_raw_os_error(30)),
            "/x/key: Read-only file system"
        );
    }

    #[test]
    fn init_key_needs_its_setting() {
        assert_eq!(init_key(None).unwrap_err(), "Required value was null.");
    }
}
