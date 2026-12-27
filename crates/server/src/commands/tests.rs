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
    assert_eq!(
        line(&["backup", "return-left-out", "k"]),
        Line::ReturnLeftOut("k".into())
    );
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
    let words =
        |reader: Option<&str>, phone: Option<&str>| Line::Appoint(reader.map(str::to_owned), phone.map(str::to_owned));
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
        &["backup", "return-left-out"],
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
