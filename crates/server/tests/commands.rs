#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::fs;
use std::io::{Seek as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use wordperch_signals::event::{Failed, Panicked};
use wordperch_signals::{hub, record};
use wordperch_store::rusqlite::Connection;
use wordperch_telemetry::Kept;
use wordperch_telemetry_api::{Gauges, Records as _};

const FAILED: &str = "WordPerch could not start or run the command: ";

struct Install {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Install {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_owned();
        Self { _dir: dir, root }
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    fn run(&self, args: &[&str], key: Option<&Path>) -> Ran {
        self.run_typing(args, key, "")
    }

    fn run_typing(&self, args: &[&str], key: Option<&Path>, typed: &str) -> Ran {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wordperch"));
        command
            .args(args)
            .current_dir(&self.root)
            .env_remove("WORDPERCH_KEY_FILE")
            .env("WORDPERCH_STATE_DIR", self.state())
            .env("WORDPERCH_ASSETS_DIR", self.root.join("assets"))
            .env("WORDPERCH_PORT", "not a port")
            .env("WORDPERCH_MANAGED", "1");
        if let Some(key) = key {
            command.env("WORDPERCH_KEY_FILE", key);
        }
        let mut typed_in = tempfile::tempfile().unwrap();
        typed_in.write_all(typed.as_bytes()).unwrap();
        typed_in.rewind().unwrap();
        let output = command.stdin(typed_in).output().unwrap();
        let err = String::from_utf8(output.stderr).unwrap();
        Ran {
            code: output.status.code().unwrap(),
            out: String::from_utf8(output.stdout).unwrap(),
            err: err.lines().last().unwrap_or_default().to_owned(),
        }
    }

    fn ok(&self, args: &[&str]) -> String {
        let ran = self.run(args, None);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.err);
        ran.out
    }

    fn refused(&self, args: &[&str], reason: &str) {
        let ran = self.run(args, None);
        assert_eq!((ran.code, ran.out.as_str()), (1, ""), "{args:?}");
        assert_eq!(ran.err, format!("{FAILED}{reason}"), "{args:?}");
    }
}

#[test]
fn an_unknown_command_line_is_refused_and_touches_nothing() {
    let install = Install::new();
    let usage = "Usage: wordperch [relay|admin claim|admin recover|admin appoint [<reader>] [<phone>]|admin password [<username>]|admin link|admin check|admin problems [<number>]|admin init-key|agents check|backup now|backup create \
                 <directory>|backup create-with-originals <directory>|backup verify <directory>|backup restore \
                 <snapshot> <new-state-directory>|backup export-since <snapshot> <writes.json>|backup import-writes \
                 <writes.json>|backup return-left-out <directory>|backup before-update <directory>|backup return-to <snapshot> <new-directory>|backup go-back <snapshot> <new-directory> <writes.json>|backup hand-back <snapshot> <new-directory>|diagnostics export <file.jsonl.gz>|diagnostics delete]";
    for line in [
        &["backup", "unknown", "snapshot"][..],
        &["admin", "claim", "now"],
        &["help"],
        &["backup", "create"],
    ] {
        install.refused(line, usage);
    }
    assert!(!install.state().exists() && !install.root.join("assets").exists());
}

#[test]
fn init_key_writes_a_new_private_key() {
    let install = Install::new();
    let ran = install.run(&["admin", "init-key"], None);
    assert_eq!(
        (ran.code, ran.err.as_str()),
        (
            1,
            "WordPerch could not start or run the command: Required value was null."
        )
    );
    let key = install.root.join("key");
    let ran = install.run(&["admin", "init-key"], Some(&key));
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, "", ""));
    assert_eq!(fs::metadata(&key).unwrap().permissions().mode() & 0o777, 0o600);
    let first = fs::read(&key).unwrap();
    wordperch_crypto::tink::Keyset::read(&key).unwrap().aead().unwrap();
    let ran = install.run(&["admin", "init-key"], Some(&key));
    assert_eq!((ran.code, ran.err), (1, format!("{FAILED}{}", key.display())));
    assert_eq!(fs::read(&key).unwrap(), first, "an existing key is kept");
    assert!(!install.state().exists(), "the key never opens the database");
}

#[test]
fn claim_and_recover_print_a_code_for_the_state_they_fit() {
    let install = Install::new();
    install.refused(
        &["admin", "recover"],
        "This server has no owner yet. Use `wordperch admin claim`.",
    );
    assert!(
        install.state().join("wordperch.sqlite3").is_file(),
        "the database was made first"
    );
    let code = install.ok(&["admin", "claim"]);
    assert_eq!(code.len(), 44, "{code:?}");
    assert!(code.ends_with('\n'));
    let db = Connection::open(install.state().join("wordperch.sqlite3")).unwrap();
    db.execute("UPDATE installation SET owner='Fixture Owner'", []).unwrap();
    install.refused(
        &["admin", "claim"],
        "An owner already exists. Use `wordperch admin recover`.",
    );
    assert_eq!(install.ok(&["admin", "recover"]).trim().len(), 43);
    let audit: Vec<String> = db
        .prepare("SELECT action FROM installation_audit ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(audit, ["claim-issued", "recovery-issued"]);
}

#[test]
fn link_gives_a_new_server_a_code_and_a_finished_one_its_address() {
    let install = Install::new();
    let link = |origin: &str, base: &str| -> serde_json::Value {
        let output = Command::new(env!("CARGO_BIN_EXE_wordperch"))
            .args(["admin", "link"])
            .current_dir(&install.root)
            .env("WORDPERCH_STATE_DIR", install.state())
            .env("WORDPERCH_ASSETS_DIR", install.root.join("assets"))
            .env("WORDPERCH_PORT", "8800")
            .env("WORDPERCH_PUBLIC_ORIGIN", origin)
            .env("WORDPERCH_BASE_PATH", base)
            .output()
            .unwrap();
        assert!(output.status.success());
        let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let code = answer["link"]
            .as_str()
            .unwrap()
            .split_once("code=")
            .map(|(_, code)| code);
        let log = String::from_utf8(output.stderr).unwrap();
        assert!(code.is_none_or(|code| !log.contains(code)), "{log}");
        answer
    };
    let first = link("https://books.example.com/", "/team");
    let code = first["link"]
        .as_str()
        .unwrap()
        .strip_prefix("https://books.example.com/team/reader/#/setup?code=")
        .unwrap();
    assert_eq!(code.len(), 43);
    assert_eq!(first["needsOwner"], true);
    assert!(first["expiresAt"].as_i64().unwrap() > wordperch_store::now());
    let second = link("", "");
    assert!(
        second["link"]
            .as_str()
            .unwrap()
            .starts_with("http://localhost:8800/reader/#/setup?code=")
    );
    let db = Connection::open(install.state().join("wordperch.sqlite3")).unwrap();
    db.execute("UPDATE installation SET owner='Fixture Owner'", []).unwrap();
    assert_eq!(
        link("https://books.example.com", ""),
        serde_json::json!({ "link": "https://books.example.com/reader/", "needsOwner": false, "expiresAt": null })
    );
}

#[test]
fn appoint_opens_one_phone_and_prints_nothing_secret() {
    let install = Install::new();
    let appoint = &["admin", "appoint"];
    install.refused(appoint, "This server has no owner yet. Use `wordperch admin claim`.");
    let db = Connection::open(install.state().join("wordperch.sqlite3")).unwrap();
    db.execute("UPDATE installation SET owner='Fixture Owner'", []).unwrap();
    install.refused(
        appoint,
        "Nobody reads here yet. Open the WordPerch app on a phone and set up this server there.",
    );
    db.execute_batch(
        "INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES('r1','Ada',x'01',1,1);
         INSERT INTO reader_session VALUES(zeroblob(32),'r1',99999999999);
         UPDATE session_device SET id='p1',kind='phone',reported_name='Pocket',last_active_at=unixepoch();",
    )
    .unwrap();
    let said = install.ok(appoint);
    assert!(
        said.starts_with("Ada can now become the admin on Pocket (used just now).\n"),
        "{said}"
    );
    let stored: String = db
        .query_row("SELECT id FROM admin_approval WHERE state='approved'", [], |r| r.get(0))
        .unwrap();
    assert!(!said.contains(&stored));
    let snapshot = install.root.join("snapshot");
    install.ok(&["backup", "create", snapshot.to_str().unwrap()]);
    let restored = install.root.join("restored");
    install.ok(&[
        "backup",
        "restore",
        snapshot.to_str().unwrap(),
        restored.to_str().unwrap(),
    ]);
    let kept: i64 = Connection::open(restored.join("wordperch.sqlite3"))
        .unwrap()
        .query_row("SELECT count(*) FROM admin_approval", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, 0, "a restored backup has no open appointment");
}

#[test]
fn an_update_can_return_to_the_data_before_it() {
    let install = Install::new();
    install.ok(&["admin", "claim"]);
    let before = install.ok(&["backup", "before-update", "before"]);
    assert_eq!(install.ok(&["backup", "verify", "before"]), before);
    let live = Connection::open(install.state().join("wordperch.sqlite3")).unwrap();
    live.execute(
        "INSERT INTO installation_audit(action, occurred_at) VALUES('after-update', 2)",
        [],
    )
    .unwrap();
    install.ok(&["backup", "return-to", "before", "ready"]);
    let later = |db: &Connection| -> i64 {
        let asked = "SELECT count(*) FROM installation_audit WHERE action='after-update'";
        db.query_row(asked, [], |row| row.get(0)).unwrap()
    };
    let ready = Connection::open(install.root.join("ready/wordperch.sqlite3")).unwrap();
    assert_eq!((later(&ready), later(&live)), (0, 1));
}

#[test]
fn backups_are_created_verified_and_restored() {
    let install = Install::new();
    install.ok(&["admin", "claim"]);
    let snapshot = install.root.join("snapshot");
    let created = install.ok(&["backup", "create", "snapshot"]);
    assert!(
        created.starts_with(r#"{"format":1,"schema":"#) && created.ends_with("\"}\n"),
        "{created}"
    );
    assert_eq!(install.ok(&["backup", "verify", snapshot.to_str().unwrap()]), created);
    install.refused(&["backup", "create", "snapshot"], "Choose a new destination directory.");
    let restored = install.root.join("restored");
    assert_eq!(install.ok(&["backup", "restore", "snapshot", "restored"]), created);
    let db = Connection::open(restored.join("wordperch.sqlite3")).unwrap();
    let codes: i64 = db
        .query_row("SELECT count(*) FROM bootstrap_challenge", [], |r| r.get(0))
        .unwrap();
    assert_eq!(codes, 0, "the restore drops the issued code");
    install.refused(
        &["backup", "restore", "snapshot", "restored"],
        "Choose a new destination directory.",
    );
    let mut bytes = fs::read(snapshot.join("wordperch.sqlite3")).unwrap();
    bytes.extend_from_slice(b"invalid fixture trailer");
    fs::write(snapshot.join("wordperch.sqlite3"), bytes).unwrap();
    let damaged = "The database snapshot does not match its checksum manifest.";
    install.refused(&["backup", "verify", "snapshot"], damaged);
    install.refused(&["backup", "restore", "snapshot", "rejected"], damaged);
    assert!(!install.root.join("rejected").exists());
    install.refused(
        &["backup", "verify", "nothing-here"],
        "The snapshot must contain a regular database and manifest.",
    );
}

#[test]
fn a_backup_with_originals_restores_them() {
    let install = Install::new();
    install.ok(&["admin", "claim"]);
    let original = b"Synthetic original for the command line.";
    let digest = wordperch_store::snapshot::file_digest(&{
        let path = install.root.join("original");
        fs::write(&path, original).unwrap();
        path
    })
    .unwrap();
    fs::create_dir_all(install.root.join("assets/originals")).unwrap();
    fs::write(install.root.join(format!("assets/originals/{digest}.epub")), original).unwrap();
    let db = Connection::open(install.state().join("wordperch.sqlite3")).unwrap();
    db.execute_batch(&format!(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('synthetic',1,'https://fixture.example');
         INSERT INTO library_series(id) VALUES('series');
         INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('edition','series','{digest}','text-v1');"
    ))
    .unwrap();
    let created = install.ok(&["backup", "create-with-originals", "paired"]);
    assert!(
        created.starts_with(r#"{"format":2,"#)
            && created.ends_with(&format!(
                "\"originals\":[{{\"sha256\":\"{digest}\",\"bytes\":{}}}]}}\n",
                original.len()
            )),
        "{created}"
    );
    assert_eq!(install.ok(&["backup", "restore", "paired", "paired-state"]), created);
    assert_eq!(
        fs::read(install.root.join(format!("paired-state/originals/{digest}.epub"))).unwrap(),
        original
    );
    fs::remove_file(install.root.join(format!("assets/originals/{digest}.epub"))).unwrap();
    install.refused(
        &["backup", "create-with-originals", "missing"],
        "A referenced original EPUB is missing or too large.",
    );
    assert!(!install.root.join("missing").exists());
}

#[test]
fn writes_since_a_snapshot_run_here() {
    let install = Install::new();
    let writes = install.root.join("writes.json");
    let writes = writes.to_str().unwrap();
    install.refused(
        &["backup", "export-since", "snapshot", writes],
        &format!("No WordPerch database in {}.", install.state().display()),
    );
    assert!(!install.state().exists());
    install.refused(
        &["backup", "import-writes", writes],
        "Name the writes file that export-since made.",
    );
    assert!(
        install.state().join("wordperch.sqlite3").exists(),
        "the import migrated first"
    );
    let snapshot = install.root.join("snapshot");
    install.ok(&["backup", "create", snapshot.to_str().unwrap()]);
    let counts = install.ok(&["backup", "export-since", snapshot.to_str().unwrap(), writes]);
    assert!(
        counts.starts_with(r#"{"places":{"changed":0,"removed":0},"#),
        "{counts}"
    );
    let imported = install.ok(&["backup", "import-writes", writes]);
    assert_eq!(
        imported,
        "{\"applied\":{},\"keptNewer\":{},\"removed\":{},\"skipped\":{}}\n"
    );
}

#[test]
fn the_servers_own_records_are_written_to_one_private_file_and_deleted() {
    let install = Install::new();
    install.refused(&["diagnostics", "delete"], "this server has recorded nothing yet");
    fs::create_dir_all(install.state()).unwrap();
    hub::develop([("r1".to_owned(), i64::MAX)]);
    let development = hub::development("r1").unwrap();
    let kept = Kept::open(&install.state(), "2.0.0").unwrap();
    wordperch_signals::send(Panicked {
        file: "crates/library/src/lib.rs",
        line: 7,
    });
    wordperch_signals::send(Failed::of(&development, "ai", "the lighthouse chapter"));
    kept.collect(record::now(), Gauges::default()).unwrap();
    drop(kept);
    let file = install.root.join("problems.jsonl.gz");
    let name = file.to_str().unwrap();
    install.ok(&["diagnostics", "export", name]);
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let mut text = String::new();
    std::io::Read::read_to_string(
        &mut flate2::read::GzDecoder::new(fs::File::open(&file).unwrap()),
        &mut text,
    )
    .unwrap();
    let first: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(first["holds_reading_content"], false);
    assert!(text.contains("crates/library/src/lib.rs") && !text.contains("lighthouse"));
    assert_ne!(
        install.run(&["diagnostics", "export", name], None).code,
        0,
        "it never writes over a file"
    );
    install.ok(&["diagnostics", "delete"]);
    let after = install.root.join("after.jsonl.gz");
    install.ok(&["diagnostics", "export", after.to_str().unwrap()]);
    assert!(fs::metadata(&after).unwrap().len() < fs::metadata(&file).unwrap().len());
}

#[test]
fn password_changes_the_admins_password_and_keeps_every_device() {
    let install = Install::new();
    let password = &["admin", "password"];
    install.refused(
        password,
        "No single account to change. Run `wordperch admin password <username>`.",
    );
    let db = Connection::open(install.state().join("wordperch.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES('r1','Ada',x'01',1,1),('r2','Bo',x'01',1,1);
         INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
         VALUES('r1','ada','old-a',randomblob(32),1,0),('r2','bo','old-b',randomblob(32),1,0);
         INSERT INTO admin_account(principal_id,linked_at) VALUES('r1',1);
         INSERT INTO reader_session VALUES(zeroblob(32),'r1',99999999999);
         INSERT INTO admin_trusted_device(verifier,secret_verifier,trusted_at) VALUES(zeroblob(32),randomblob(32),1);",
    )
    .unwrap();
    let hash = |id: &str| -> String {
        db.query_row(
            "SELECT password_hash FROM reader_account WHERE principal_id=?",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };
    let short = install.run_typing(password, None, "too short\n");
    assert_eq!(
        (short.code, short.err),
        (
            1,
            format!("{FAILED}Choose a different password of at least 15 characters. Nothing changed.")
        )
    );
    assert_eq!(hash("r1"), "old-a");

    let phrase = "A lantern on the harbour wall";
    let ran = install.run_typing(password, None, &format!("{phrase}\n"));
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("ada has a new password.") && !ran.out.contains(phrase));
    assert!(wordperch_crypto::password::matches(phrase, Some(&hash("r1"))));
    assert_eq!(hash("r2"), "old-b", "nobody else changes");
    let code = ran.out.lines().map(str::trim).find(|l| l.len() == 43).unwrap();
    let kept: Vec<u8> = db
        .query_row(
            "SELECT recovery_verifier FROM reader_account WHERE principal_id='r1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, wordperch_crypto::tokens::verifier(code));
    let trusted: i64 = db
        .query_row(
            "SELECT count(*) FROM admin_trusted_device t JOIN reader_session s ON s.verifier=t.verifier",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(trusted, 1, "the device stays signed in and trusted");

    let other = install.run_typing(&["admin", "password", "bo"], None, "Another lantern entirely\n");
    assert_eq!(other.code, 0, "{}", other.err);
    install.refused(
        &["admin", "password", "nobody"],
        "No WordPerch account is called nobody.",
    );
}
