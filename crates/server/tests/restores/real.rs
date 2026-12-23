use super::elsewhere::there_and_back;
use super::*;

const LARGE: usize = 20 * 1024 * 1024;

fn on(server: &str) -> Value {
    let told = std::env::var("WORDPERCH_TEST_STORAGES").unwrap();
    let mut places: Value = serde_json::from_slice(&fs::read(told).unwrap()).unwrap();
    places[server].take()
}

macro_rules! on_real_storage {
    ($($name:ident: $case:ident on $server:literal;)+) => {$(
        #[test]
        #[ignore = "tests/integration/test_storage_servers.py starts the servers it needs"]
        fn $name() {
            $case(&on($server));
        }
    )+};
}

on_real_storage! {
    garage_gives_everything_back: there_and_back on "garage";
    garage_refuses_wrong_details: wrong_details_are_refused on "garage";
    garage_takes_a_new_key_and_a_second_copy: a_new_key_and_a_second_copy on "garage";
    garage_keeps_the_last_good_copy_when_full: a_full_bucket_keeps_its_last_good_copy on "garage-small";
    versity_gives_everything_back: there_and_back on "versity";
    versity_refuses_wrong_details: wrong_details_are_refused on "versity";
    versity_takes_a_new_key_and_a_second_copy: a_new_key_and_a_second_copy on "versity";
}

fn wrong_details_are_refused(storage: &Value) {
    let server = Server::empty();
    for (field, wrong, code) in [
        ("secret", "another", "storage_key_refused"),
        ("keyId", "GK0123456789abcdef01234567", "storage_key_refused"),
        ("address", "http://127.0.0.1:9", "storage_unreachable"),
    ] {
        let mut changed = storage.clone();
        changed[field] = json!(wrong);
        assert_eq!(server.refuses("PUT", "", &changed), code, "{field}");
    }
    let mut changed = storage.clone();
    changed["bucket"] = json!("no-such-bucket");
    let code = server.refuses("PUT", "", &changed);
    assert!(
        ["storage_failed", "storage_key_refused"].contains(&code.as_str()),
        "{code}"
    );
    assert_eq!(server.storage(), Value::Null);
}

fn a_new_key_and_a_second_copy(storage: &Value) {
    let server = Server::claimed();
    server.add_book("large", &vec![b'a'; LARGE]);
    let first = server.copies_to(storage);
    server.until_copied(1);
    server.copy_now();
    server.until_copied(2);
    assert_eq!(server.found(storage, &first).as_array().unwrap().len(), 2);
    let renewed = server.told("POST", "/recovery-key", &json!({}));
    let second = renewed.body["recoveryKey"].as_str().unwrap().to_owned();
    server.confirms(&second);
    server.until_copied(3);
    let found = server.found(storage, &second);
    assert_eq!((found.as_array().unwrap().len(), &found[0]["books"]), (1, &json!(2)));
    assert_eq!(found[0]["complete"], true);
}

fn a_full_bucket_keeps_its_last_good_copy(storage: &Value) {
    let server = Server::claimed();
    let key = server.copies_to(storage);
    server.until_copied(1);
    let noise: Vec<u8> = (0..LARGE).map(|at| b'a' + u8::try_from(at % 23).unwrap()).collect();
    server.add_book("large", &noise);
    server.copy_now();
    let reason = server.until_failed();
    assert!(
        ["storage_full", "storage_key_refused"].contains(&reason.as_str()),
        "{reason}"
    );
    let found = server.found(storage, &key);
    assert_eq!(
        (found.as_array().unwrap().len(), &found[0]["complete"]),
        (1, &json!(true))
    );
}
