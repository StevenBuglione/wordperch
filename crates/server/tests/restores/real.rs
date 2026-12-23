use super::elsewhere::there_and_back;
use super::*;

const LARGE: usize = 20 * 1024 * 1024;

#[test]
#[ignore = "tests/integration/test_storage_servers.py starts the servers it needs"]
fn copies_go_to_real_storage_and_come_back() {
    let told = std::env::var("WORDPERCH_TEST_STORAGES").unwrap();
    let places: Vec<Value> = serde_json::from_slice(&fs::read(told).unwrap()).unwrap();
    assert_eq!(places.len(), 2);
    for place in places {
        let mut storage = place.clone();
        for extra in ["name", "small"] {
            storage.as_object_mut().unwrap().remove(extra);
        }
        let begun = Instant::now();
        let done = |what: &str| println!("{} {what} after {:?}", place["name"], begun.elapsed());
        there_and_back(&storage);
        done("gave everything back");
        wrong_details_are_refused(&storage);
        done("refused wrong details");
        a_new_key_and_a_second_copy(&storage);
        done("took a second copy and a new key");
        if let Some(small) = place["small"].as_str() {
            storage["bucket"] = json!(small);
            a_full_bucket_keeps_its_last_good_copy(&storage);
            done("filled up");
        }
    }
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
