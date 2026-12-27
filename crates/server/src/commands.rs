use std::ffi::OsString;
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use wordperch_accounts::owner::{self, FirstStart};
use wordperch_store::replace::Access;
use wordperch_store::snapshot::{self, SnapshotError};
use wordperch_store::{DATABASE_FILE, Folders, Store};
use wordperch_telemetry::Kept;
use wordperch_telemetry_api::{Erase, Records as _};

pub(crate) const USAGE: &str = "Usage: wordperch [relay|admin claim|admin recover|admin appoint [<reader>] [<phone>]|admin password [<username>]|admin link|admin check|admin problems [<number>]|admin init-key|agents check|\
backup now|backup create <directory>|backup create-with-originals <directory>|backup verify <directory>|\
backup restore <snapshot> <new-state-directory>|backup export-since <snapshot> <writes.json>|\
backup import-writes <writes.json>|backup before-update <directory>|\
backup return-to <snapshot> <new-directory>|\
backup go-back <snapshot> <new-directory> <writes.json>|backup hand-back <snapshot> <new-directory>|diagnostics export <file.jsonl.gz>|diagnostics delete]";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Verify(PathBuf),
    Restore(PathBuf, PathBuf),
    Relay,
    Create(PathBuf),
    CreateWithOriginals(PathBuf),
    Claim,
    Link,
    Check,
    Problems(Option<i64>),
    SetupFacts,
    AddBooks(PathBuf),
    NoBooksYet,
    BackUpNow,
    Recover,
    Appoint(Option<String>, Option<String>),
    Password(Option<String>),
    InitKey,
    AgentsCheck,
    ExportSince(PathBuf, PathBuf),
    ImportWrites(PathBuf),
    BeforeUpdate(PathBuf),
    ReturnTo(PathBuf, PathBuf),
    HandBack(PathBuf, PathBuf),
    GoBack(PathBuf, PathBuf, PathBuf),
    Diagnostics(PathBuf),
    ForgetDiagnostics,
    Usage,
}

impl Line {
    pub(crate) fn parse(args: &[OsString]) -> Self {
        let words: Vec<&str> = args.iter().map(|a| a.to_str().unwrap_or("\u{0}")).collect();
        match (words.as_slice(), args) {
            (["backup", "verify", _], [_, _, source]) => Self::Verify(source.into()),
            (["backup", "restore", _, _], [_, _, source, target]) => Self::Restore(source.into(), target.into()),
            (["relay"], _) => Self::Relay,
            (["backup", "export-since", _, _], [_, _, snapshot, target]) => {
                Self::ExportSince(snapshot.into(), target.into())
            }
            (["backup", "import-writes", _], [_, _, file]) => Self::ImportWrites(file.into()),
            (["backup", "before-update", _], [_, _, target]) => Self::BeforeUpdate(target.into()),
            (["backup", "return-to", _, _], [_, _, snapshot, target]) => Self::ReturnTo(snapshot.into(), target.into()),
            (["backup", "go-back", _, _, _], [_, _, snapshot, target, file]) => {
                Self::GoBack(snapshot.into(), target.into(), file.into())
            }
            (["backup", "hand-back", _, _], [_, _, snapshot, target]) => Self::HandBack(snapshot.into(), target.into()),
            (["diagnostics", "export", _], [_, _, file]) => Self::Diagnostics(file.into()),
            (["diagnostics", "delete"], _) => Self::ForgetDiagnostics,
            (["backup", "create", _], [_, _, target]) => Self::Create(target.into()),
            (["backup", "create-with-originals", _], [_, _, target]) => Self::CreateWithOriginals(target.into()),
            (["admin", "claim"], _) => Self::Claim,
            (["admin", "link"], _) => Self::Link,
            (["admin", "check"], _) => Self::Check,
            (["admin", "setup"], _) => Self::SetupFacts,
            (["admin", "books", _], [_, _, folder]) => Self::AddBooks(folder.into()),
            (["admin", "books-later"], _) => Self::NoBooksYet,
            (["admin", "problems"], _) => Self::Problems(None),
            (["admin", "problems", number], _) => number
                .parse()
                .map_or(Self::Usage, |number| Self::Problems(Some(number))),
            (["backup", "now"], _) => Self::BackUpNow,
            (["admin", "recover"], _) => Self::Recover,
            (["admin", "appoint"], _) => Self::Appoint(None, None),
            (["admin", "appoint", reader], _) if name(reader) => Self::Appoint(Some((*reader).to_owned()), None),
            (["admin", "appoint", reader, phone], _) if name(reader) && name(phone) => {
                Self::Appoint(Some((*reader).to_owned()), Some((*phone).to_owned()))
            }
            (["admin", "password"], _) => Self::Password(None),
            (["admin", "password", username], _) if name(username) => Self::Password(Some((*username).to_owned())),
            (["admin", "init-key"], _) => Self::InitKey,
            (["agents", "check"], _) => Self::AgentsCheck,
            _ => Self::Usage,
        }
    }
}

fn name(word: &str) -> bool {
    !word.trim().is_empty() && !word.starts_with('-') && !word.contains('\0')
}

pub(crate) fn run(line: Line) -> ExitCode {
    let answer = match line {
        Line::Relay => crate::relay::command(),
        Line::AgentsCheck => agents_check(),
        Line::ExportSince(snapshot, target) => export_since(&snapshot, &target),
        Line::ImportWrites(file) => import_writes(&file),
        Line::BeforeUpdate(target) => before_update(&target),
        Line::ReturnTo(snapshot, target) => return_to(&snapshot, &target, Access::AsBackedUp),
        Line::HandBack(snapshot, target) => return_to(&snapshot, &target, Access::AsToday),
        Line::GoBack(snapshot, target, file) => go_back(&snapshot, &target, &file),
        Line::Diagnostics(file) => diagnostics(&file),
        Line::ForgetDiagnostics => forget_diagnostics(),
        Line::Usage => Err(USAGE.to_owned()),
        Line::Verify(source) => snapshot::verify(&source).map(|m| Some(m.to_line())).map_err(said),
        Line::Restore(source, target) => restore(&source, &target),
        Line::Create(target) => backup(&target, false),
        Line::CreateWithOriginals(target) => backup(&target, true),
        Line::Claim => issue(false),
        Line::Link => link(),
        Line::Check => crate::checkup::check(),
        Line::Problems(number) => crate::checkup::problems(number),
        Line::SetupFacts => crate::setup::facts(),
        Line::AddBooks(folder) => crate::setup::add_books(&folder),
        Line::NoBooksYet => crate::setup::no_books_yet(),
        Line::BackUpNow => crate::checkup::back_up_now(),
        Line::Recover => issue(true),
        Line::Appoint(reader, phone) => crate::appoint::command(reader.as_deref(), phone.as_deref()),
        Line::Password(username) => crate::password::command(username.as_deref()),
        Line::InitKey => init_key(std::env::var_os("WORDPERCH_KEY_FILE")).map(|()| None),
    };
    finish(answer)
}

fn restore(source: &Path, target: &Path) -> Result<Option<String>, String> {
    let manifest = snapshot::restore(source, target, wordperch_store::migrations()).map_err(said)?;
    let told = match crate::restored::note(target, &crate::restored::How::ByCommand) {
        Ok(found) => crate::restored::words(&found),
        Err(error) => vec![format!(
            "The backup is restored. Which plugins it used couldn't be read ({error}), so check Plugins after WordPerch starts."
        )],
    };
    for line in told {
        drop(writeln!(io::stderr(), "{line}"));
    }
    Ok(Some(manifest.to_line()))
}

fn finish(answer: Result<Option<String>, String>) -> ExitCode {
    match answer {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(line)) => {
            if writeln!(io::stdout(), "{line}").is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(problem) => refused(&problem),
    }
}

pub(crate) fn refused(problem: &str) -> ExitCode {
    drop(writeln!(
        io::stderr(),
        "WordPerch could not start or run the command: {problem}"
    ));
    ExitCode::FAILURE
}

fn agents_check() -> Result<Option<String>, String> {
    let shelf = wordperch_plugins::shelf::source(&|name: &str| std::env::var(name).ok());
    let harnesses = wordperch_plugins::harness::Shelved::new(shelf.into());
    let check = wordperch_providers::check::Check::system(std::sync::Arc::new(harnesses));
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(check.run(&|line| drop(writeln!(io::stderr(), "{line}"))))
        .map(Some)
}

pub(crate) fn store() -> Result<(Store, Folders), String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    wordperch_store::migrate(&folders.state, &folders.assets).map_err(|e| e.to_string())?;
    let store = Store::open(folders.state.join(DATABASE_FILE)).map_err(|e| e.to_string())?;
    Ok((store, folders))
}

fn backup(target: &Path, originals: bool) -> Result<Option<String>, String> {
    let (store, folders) = store()?;
    let assets = originals.then_some(folders.assets.as_path());
    let manifest = snapshot::write(&store, target, assets, &mut |_, _| true, &now).map_err(said)?;
    Ok(Some(manifest.to_line()))
}

fn export_since(snapshot: &Path, target: &Path) -> Result<Option<String>, String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    let writes =
        wordperch_store::writes::export_since(&folders.state, snapshot, target, &now).map_err(|e| e.to_string())?;
    Ok(Some(writes.summary()))
}

fn import_writes(file: &Path) -> Result<Option<String>, String> {
    let (store, _) = store()?;
    let imported = wordperch_store::writes::import_writes(&store, file).map_err(|e| e.to_string())?;
    Ok(Some(imported.to_json()))
}

fn before_update(target: &Path) -> Result<Option<String>, String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    let store = Store::open(folders.state.join(DATABASE_FILE)).map_err(|e| e.to_string())?;
    let sources = snapshot::Sources {
        assets: Some(&folders.assets),
        earlier: Some(&folders.assets),
    };
    let whole = snapshot::write_from(&store, target, sources, &mut |_, _| true, &now);
    let manifest = whole
        .or_else(|_| snapshot::write(&store, target, None, &mut |_, _| true, &now))
        .map_err(said)?;
    Ok(Some(manifest.to_line()))
}

fn return_to(snapshot: &Path, target: &Path, access: Access) -> Result<Option<String>, String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    let effects = wordperch_store::replace::prepare_return(&folders.state, &folders.assets, snapshot, target, access)
        .map_err(|e| e.to_string())?;
    Ok(Some(
        serde_json::json!({ "accessKept": effects.access_kept }).to_string(),
    ))
}

fn go_back(snapshot: &Path, target: &Path, file: &Path) -> Result<Option<String>, String> {
    let folders = Folders::from_env().map_err(|e| e.to_string())?;
    let back =
        wordperch_store::replace::prepare_going_back(&folders.state, &folders.assets, snapshot, target, file, &now)
            .map_err(|e| e.to_string())?;
    let (access_kept, tvs) = (back.access_kept, back.tvs_signed_out);
    let said = match back.writes {
        Ok(brought) => serde_json::json!({
            "accessKept": access_kept,
            "tvsSignedOut": tvs,
            "written": brought.written,
            "brought": brought.brought,
            "leftOut": brought.left_out,
        }),
        Err(error) => {
            serde_json::json!({ "accessKept": access_kept, "tvsSignedOut": tvs, "failed": error.to_string() })
        }
    };
    Ok(Some(said.to_string()))
}

fn records() -> Result<Kept, String> {
    crate::checkup::records()?.ok_or_else(|| "this server has recorded nothing yet".to_owned())
}

fn diagnostics(target: &Path) -> Result<Option<String>, String> {
    let records = records()?;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)
        .map_err(|error| file_error(target, &error))?;
    let mut packed = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    records.file(None, None, &mut packed).map_err(|e| e.to_string())?;
    packed.finish().map_err(|error| file_error(target, &error))?;
    Ok(Some(format!(
        "Wrote {}. It holds errors, timings and device details, and no books, notes, searches or chats.",
        target.display()
    )))
}

fn forget_diagnostics() -> Result<Option<String>, String> {
    records()?.erase(Erase::Everything).map_err(|e| e.to_string())?;
    Ok(Some(
        "Deleted what this server recorded about itself and its devices.".to_owned(),
    ))
}

fn now() -> String {
    wordperch_core::java::instant_of(std::time::SystemTime::now())
}

fn issue(recovery: bool) -> Result<Option<String>, String> {
    let (store, _) = store()?;
    let claimed = store.read(owner::name).map_err(|e| e.to_string())?.is_some();
    match (claimed, recovery) {
        (true, false) => Err(format!("An owner already exists. Use `{}`.", here("admin recover"))),
        (false, true) => Err(format!("This server has no owner yet. Use `{}`.", here("admin claim"))),
        _ => store
            .write(|tx| owner::issue(tx, recovery, wordperch_store::now()))
            .map(Some)
            .map_err(|e| e.to_string()),
    }
}

pub(crate) fn here(words: &str) -> String {
    wordperch_http::api::command_here(&|name| std::env::var(name).ok(), words)
}

fn setup_link(reader: &str, code: &str) -> String {
    format!("{reader}#/setup?code={code}")
}

fn link() -> Result<Option<String>, String> {
    let reader = crate::own_reader_address().map_err(|error| format!("{error:#}"))?;
    let (store, _) = store()?;
    let now = wordperch_store::now();
    let code = store
        .write(|tx| match owner::name(tx)? {
            Some(_) => Ok(None),
            None => owner::issue(tx, false, now).map(Some),
        })
        .map_err(|e: wordperch_accounts::Error| e.to_string())?;
    let answer = serde_json::json!({
        "link": code.as_deref().map_or_else(|| reader.clone(), |code| setup_link(&reader, code)),
        "needsOwner": code.is_some(),
        "expiresAt": code.is_some().then_some(now + owner::CODE_SECONDS),
    });
    Ok(Some(answer.to_string()))
}

#[derive(Debug, PartialEq, Eq)]
enum Greeting {
    Nothing,
    NoOwner,
    CodeWaiting,
    Printed(String),
}

fn greeting(store: &Store, reader: &str, managed: bool, now: i64) -> Result<Greeting, wordperch_accounts::Error> {
    if managed {
        let owner = store.read(owner::name)?;
        return Ok(owner.map_or(Greeting::NoOwner, |_| Greeting::Nothing));
    }
    Ok(match store.write(|tx| owner::first_start(tx, now))? {
        FirstStart::Owned => Greeting::Nothing,
        FirstStart::CodeWaiting => Greeting::CodeWaiting,
        FirstStart::Issued(code) => Greeting::Printed(welcome(reader, &code)),
    })
}

pub(crate) fn greet_first_owner(reader: &str, managed: bool) {
    let greeting = store().and_then(|(store, _)| {
        greeting(&store, reader, managed, wordperch_store::now()).map_err(|error| error.to_string())
    });
    match greeting {
        Ok(Greeting::Nothing) => {}
        Ok(Greeting::NoOwner) => {
            tracing::info!("this server has no owner yet; run `wordperch connect` on this computer to set it up");
        }
        Ok(Greeting::CodeWaiting) => tracing::info!(
            command = here("admin claim"),
            "this server has no owner yet; the setup code you already have still works, and the command makes another"
        ),
        Ok(Greeting::Printed(said)) => drop(writeln!(io::stderr(), "{said}")),
        Err(problem) => {
            tracing::warn!(
                problem,
                command = here("admin claim"),
                "could not make a setup code; run the command for one"
            );
        }
    }
}

fn welcome(reader: &str, code: &str) -> String {
    let minutes = owner::CODE_SECONDS / 60;
    let how = if reader.starts_with("https:") {
        "Paste this link into the WordPerch app, or open it in a browser:"
    } else {
        "Open this link in a browser on this computer:"
    };
    format!(
        "\n  Set up WordPerch\n\n  {how}\n  \
         {link}\n\n  Or enter this setup code:\n  {code}\n\n  \
         It works once, for {minutes} minutes. Restart WordPerch for a new one. Keep it private.\n",
        link = setup_link(reader, code)
    )
}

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

fn file_error(path: &Path, error: &io::Error) -> String {
    let path = path.display();
    let bare = matches!(
        error.kind(),
        io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
    );
    if bare {
        return path.to_string();
    }
    let reason = error.to_string();
    let reason = reason.split(" (os error").next().unwrap_or_default();
    format!("{path}: {reason}")
}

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
    use wordperch_manager_api::Code;

    use super::*;

    fn line(words: &[&str]) -> Line {
        Line::parse(&words.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn backup_lines_are_matched_exactly() {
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
        assert_eq!(line(&["backup", "now"]), Line::BackUpNow);
        assert_eq!(
            line(&["backup", "export-since", "s", "w"]),
            Line::ExportSince("s".into(), "w".into())
        );
        assert_eq!(line(&["backup", "import-writes", "w"]), Line::ImportWrites("w".into()));
        assert_eq!(line(&["backup", "before-update", "d"]), Line::BeforeUpdate("d".into()));
        assert_eq!(
            line(&["backup", "go-back", "s", "d", "w"]),
            Line::GoBack("s".into(), "d".into(), "w".into())
        );
        assert_eq!(
            line(&["backup", "return-to", "s", "d"]),
            Line::ReturnTo("s".into(), "d".into())
        );
        assert_eq!(
            line(&["backup", "hand-back", "s", "d"]),
            Line::HandBack("s".into(), "d".into())
        );
    }

    #[test]
    fn admin_lines_are_matched_exactly() {
        assert_eq!(line(&["admin", "claim"]), Line::Claim);
        assert_eq!(line(&["admin", "link"]), Line::Link);
        assert_eq!(line(&["admin", "recover"]), Line::Recover);
        assert_eq!(line(&["admin", "check"]), Line::Check);
        assert_eq!(line(&["admin", "problems"]), Line::Problems(None));
        assert_eq!(line(&["admin", "problems", "7"]), Line::Problems(Some(7)));
        assert_eq!(line(&["admin", "setup"]), Line::SetupFacts);
        assert_eq!(line(&["admin", "books", "/b"]), Line::AddBooks("/b".into()));
        assert_eq!(line(&["admin", "books-later"]), Line::NoBooksYet);
        assert_eq!(line(&["admin", "init-key"]), Line::InitKey);
        let words = |reader: Option<&str>, phone: Option<&str>| {
            Line::Appoint(reader.map(str::to_owned), phone.map(str::to_owned))
        };
        assert_eq!(line(&["admin", "appoint"]), words(None, None));
        assert_eq!(line(&["admin", "appoint", "Ada"]), words(Some("Ada"), None));
        assert_eq!(
            line(&["admin", "appoint", "Ada", "Ada's iPhone"]),
            words(Some("Ada"), Some("Ada's iPhone"))
        );
        assert_eq!(line(&["agents", "check"]), Line::AgentsCheck);
        assert_eq!(line(&["relay"]), Line::Relay);
    }

    #[test]
    fn any_other_line_shows_how_to_use_it() {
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
            &["admin", "link", "now"],
            &["admin", "check", "now"],
            &["admin", "setup", "now"],
            &["admin", "books"],
            &["admin", "books-later", "now"],
            &["admin", "problems", "all"],
            &["backup", "now", "s"],
            &["admin", "appoint", "--help"],
            &["admin", "appoint", ""],
            &["admin", "appoint", "Ada", "phone", "now"],
            &["agents", "check", "now"],
            &["relay", "now"],
            &["help"],
            &[""],
        ] {
            assert_eq!(line(other), Line::Usage, "{other:?}");
        }
    }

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
    fn the_first_start_message_carries_a_link_the_app_can_read() {
        let code = "c".repeat(43);
        let said = welcome("https://books.example.com/team/reader/", &code);
        assert!(said.contains(&format!("https://books.example.com/team/reader/#/setup?code={code}\n")));
        assert!(said.contains("works once, for 15 minutes"));
        assert!(said.contains("into the WordPerch app"));
        let local = welcome("http://localhost:8785/reader/", &code);
        assert!(
            !local.contains("into the WordPerch app"),
            "the app only opens secure addresses"
        );
    }

    #[test]
    fn a_managed_server_never_prints_or_makes_a_code_and_any_other_still_does() {
        let folder = tempfile::tempdir().unwrap();
        wordperch_store::migrate(folder.path(), folder.path()).unwrap();
        let store = Store::open(folder.path().join(DATABASE_FILE)).unwrap();
        let codes = || -> i64 {
            store
                .read(|db| {
                    Ok::<_, wordperch_store::Error>(db.query_row(
                        "SELECT count(*) FROM bootstrap_challenge",
                        [],
                        |row| row.get(0),
                    )?)
                })
                .unwrap()
        };
        let greet = |managed| greeting(&store, "https://books.example.com/reader/", managed, 5).unwrap();
        assert_eq!(greet(true), Greeting::NoOwner);
        assert_eq!(codes(), 0);
        assert!(matches!(greet(false), Greeting::Printed(said) if said.contains("#/setup?code=")));
        assert_eq!(codes(), 1);
        assert_eq!(greet(false), Greeting::CodeWaiting);
        store
            .write(|tx| Ok::<_, wordperch_store::Error>(tx.execute("UPDATE installation SET owner='Ada'", [])?))
            .unwrap();
        assert_eq!((greet(true), greet(false)), (Greeting::Nothing, Greeting::Nothing));
    }

    #[test]
    fn every_server_command_the_catalogue_names_exists() {
        let ours = Code::ALL
            .iter()
            .filter_map(|code| code.fix()?.strip_prefix("wordperch "))
            .filter(|fix| fix.starts_with("admin ") || fix.starts_with("backup "));
        for fix in ours.clone() {
            let words: Vec<&str> = fix.split(' ').collect();
            assert_ne!(line(&words), Line::Usage, "{fix}");
        }
        assert!(ours.count() > 1);
    }

    #[test]
    fn init_key_needs_its_setting() {
        assert_eq!(init_key(None).unwrap_err(), "Required value was null.");
    }
}
