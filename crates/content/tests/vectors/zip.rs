use serde_json::Value;
use wordperch_content::zip::ZipFile;

use super::{fixture, root, sha256_hex, str_of};

#[test]
fn an_end_header_that_counts_too_many_entries_opens_as_on_jdk_17_0_20() {
    let zip = ZipFile::open(&root().join("corpus/zip/count-high.zip")).expect("17.0.20 opens it");
    let names: Vec<&str> = zip.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["a.txt"]);
    let entry = zip.entry("a.txt").expect("a.txt");
    assert_eq!(zip.read(&entry, 1 << 20).expect("readable"), b"1");
}

#[test]
fn archives_read_as_java_util_zip_reads_them() {
    let vectors = fixture("zip.json");
    for (name, expected) in vectors.as_object().unwrap() {
        let opened = ZipFile::open(&root().join("corpus").join(name));
        if let Some(error) = expected.get("error") {
            assert!(opened.is_err(), "{name} opens, but Java refuses it: {error}");
            continue;
        }
        let zip = opened.unwrap_or_else(|e| panic!("{name} refused ({e}), but Java opens it"));
        let entries: Vec<Value> = zip
            .entries()
            .iter()
            .map(|e| {
                serde_json::json!({"name": e.name, "size": e.size, "compressedSize": e.compressed_size,
                    "method": e.method, "directory": e.is_directory()})
            })
            .collect();
        assert_eq!(&Value::Array(entries), &expected["entries"], "{name} entries");
        for lookup in expected["lookups"].as_array().unwrap() {
            let (wanted, found) = (str_of(&lookup[0]), &lookup[1]);
            let entry = zip.entry(wanted);
            let Some(entry) = entry else {
                assert!(found.is_null(), "{name}: {wanted:?} not found, but Java finds {found}");
                continue;
            };
            assert_eq!(entry.name, str_of(&found["name"]), "{name}: {wanted:?}");
            assert_eq!(entry.size, found["size"].as_u64().unwrap(), "{name}: {wanted:?} size");
            match zip.read(&entry, 1 << 20) {
                Ok(bytes) => {
                    assert!(
                        found.get("readError").is_none(),
                        "{name}: {wanted:?} reads, but Java fails: {found}"
                    );
                    assert_eq!(
                        u64::try_from(bytes.len()).unwrap(),
                        found["length"].as_u64().unwrap(),
                        "{name}: {wanted:?} length"
                    );
                    assert_eq!(sha256_hex(&bytes), str_of(&found["sha256"]), "{name}: {wanted:?} bytes");
                }
                Err(e) => assert!(
                    found.get("readError").is_some(),
                    "{name}: {wanted:?} fails ({e}), but Java reads it"
                ),
            }
        }
    }
}
