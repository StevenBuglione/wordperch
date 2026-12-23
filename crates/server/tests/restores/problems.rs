use wordperch_testkit::s3::{SECRET, Trouble};

use super::elsewhere::Bucket;
use super::*;

impl Server {
    fn records(&self) -> Connection {
        Connection::open(self.state().join("telemetry.sqlite3")).unwrap()
    }

    fn problems(&self) -> Vec<String> {
        let page = self.as_owner("GET", "admin/diagnostics").body;
        let problems = page["problems"].as_array().unwrap().iter();
        problems
            .map(|problem| problem["text"].as_str().unwrap().to_owned())
            .collect()
    }

    fn everything_recorded(&self) -> String {
        ["telemetry.sqlite3", "telemetry.sqlite3-wal"]
            .iter()
            .filter_map(|name| fs::read(self.state().join(name)).ok())
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .collect()
    }
}

#[test]
fn a_failed_copy_is_told_in_plain_words_and_development_mode_records_no_key() {
    let bucket = Bucket::new();
    let mut server = Server::claimed();
    server.owner = format!("{}; wordperch-reader={READER}", server.owner);
    let developing = server.as_owner("PUT", "me/diagnostics/development");
    assert_eq!(developing.status, 200, "{}", developing.body);
    let details = bucket.details();
    let key = server.copies_to(&details);
    server.until_copied(1);
    let copy = server.found(&details, &key)[0]["copy"].clone();
    let typed = key.to_lowercase().replace('-', " ");

    bucket.s3.suffers(|_| Some(Trouble::KeyRefused));
    assert_eq!(server.refuses("PUT", "", &details), "storage_key_refused");
    let mut search = json!({"storage": details, "recoveryKey": typed});
    assert_eq!(server.refuses("POST", "/find", &search), "storage_key_refused");
    server.copy_now();
    server.until_failed();
    search["copy"] = copy;
    assert_eq!(server.told("POST", "/restore", &search).status, 202);
    assert_eq!(server.fetched()["reason"], "storage_key_refused");

    let expected = [
        "Copying a backup to your storage didn’t finish: the storage refused the key",
        "Fetching a backup from your storage didn’t finish: the storage refused the key",
    ];
    server.until("both problems are listed", || {
        let problems = server.problems();
        expected.iter().all(|text| problems.iter().any(|told| told == text))
    });
    let mut problems = server.problems();
    problems.retain(|told| told != "Your library didn’t answer");
    problems.sort_unstable();
    assert_eq!(problems, expected);

    let developed: i64 = server
        .records()
        .query_row(
            "SELECT count(*) FROM record WHERE level=1 AND fields LIKE '%backup-storage%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(developed > 0, "development mode recorded these requests");
    let recorded = server.everything_recorded();
    let end = key.get(key.len() - 9..).unwrap();
    for secret in [SECRET, &key, &key.replace('-', ""), &typed, end] {
        assert!(!recorded.contains(secret), "a record holds a key");
        assert!(!server.log().contains(secret), "the log holds a key");
    }
}
