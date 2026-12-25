use serde_json::{Value, json};
use wordperch_plugin_cli::catalog::{Listed, document};

fn fixture(path: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(format!("{}/../../fixtures/{path}", env!("CARGO_MANIFEST_DIR")))
}

fn listed() -> Result<Listed, String> {
    let digest = "0123456789abcdef".repeat(4);
    Listed::read(&format!(
        "example/plugins/open-library@sha256:{digest}=openlibrary.wasm"
    ))
}

#[test]
fn an_entry_says_what_the_package_says() {
    let package = fixture("../shelf/openlibrary.wasm").expect("the Open Library package");
    let listed = listed().unwrap();
    let entry = listed.entry(&package).unwrap();
    assert_eq!(listed.entry_with_publisher(&package, Some("Other")).unwrap(), entry);
    let manifest: Value =
        serde_json::from_slice(&fixture("../contract-fixtures/openlibrary.json").expect("its manifest")).unwrap();
    for (field, from) in [
        ("id", "id"),
        ("name", "name"),
        ("version", "version"),
        ("publisher", "author"),
        ("permissions", "permissions"),
    ] {
        assert_eq!(entry[field], manifest[from], "{field}");
    }
    assert_eq!(entry["pluginApi"], json!({"min": "2.8"}));
    assert_eq!(
        entry["package"],
        json!({"repository": "example/plugins/open-library", "digest": listed.digest, "size": package.len()})
    );
    let whole: Value = serde_json::from_str(&document("Example plugins", std::slice::from_ref(&entry))).unwrap();
    assert_eq!(whole, json!({"name": "Example plugins", "plugins": [entry]}));
}

#[test]
fn a_package_the_server_would_refuse_is_not_listed() {
    assert_eq!(
        listed().unwrap().entry(b"PK\x03\x04").unwrap_err(),
        ["This is not a WebAssembly component."]
    );
    let nameless = fixture("probe/probe.wasm").expect("probe/probe.wasm");
    let provided = listed()
        .unwrap()
        .entry_with_publisher(&nameless, Some("Publisher"))
        .unwrap();
    assert_eq!(provided["publisher"], "Publisher");
    assert!(listed().unwrap().entry_with_publisher(&nameless, Some(" ")).is_err());
    assert_eq!(
        listed().unwrap().entry(&nameless).unwrap_err(),
        ["plugin.json: a listed plugin names its author; owners see it as the publisher"]
    );
}

#[test]
fn a_package_is_named_by_repository_and_digest() {
    let digest = "0".repeat(64);
    for wrong in [
        "example/lookup".to_owned(),
        "example/lookup=a.wasm".to_owned(),
        "example/lookup@sha256:00=a.wasm".to_owned(),
        format!("@sha256:{digest}=a.wasm"),
        format!("example/lookup@sha256:{digest}="),
    ] {
        assert!(
            Listed::read(&wrong).unwrap_err().contains("write <repository>@sha256"),
            "{wrong}"
        );
    }
    let hosted = Listed::read(&format!("ghcr.io/example/lookup@sha256:{digest}=a.wasm"));
    assert!(hosted.unwrap_err().contains("leave out the registry's host"));
}
