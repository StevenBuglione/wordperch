//! Manifest rules for plugin API 2: Kotlin's `PluginManifest.problems()` and the plugin kit's `ManifestCheck`, with
//! `api` 2 and no `main`.

use wordperch_plugin::manifest::{self, Manifest, check};

fn problems(json: &str) -> Vec<String> {
    check(json).1.problems
}

#[test]
fn a_valid_manifest_has_no_problems_and_writes_compactly() {
    let json = r#"{
        "id": "fixture.greeter", "name": "Greeter", "version": "1.0.0", "api": 2,
        "description": "Says hello.", "author": "WordPerch",
        "permissions": ["storage", "network:openlibrary.org", "events:book.finished"],
        "settings": [{"key": "apiKey", "label": "API key", "type": "SECRET", "required": true}]
    }"#;
    let (manifest, report) = check(json);
    assert!(report.ok(), "{report:?}");
    assert!(report.advice.is_empty(), "{report:?}");
    assert_eq!(
        manifest.unwrap().to_json(),
        r#"{"id":"fixture.greeter","name":"Greeter","version":"1.0.0","api":2,"description":"Says hello.","author":"WordPerch","permissions":["storage","network:openlibrary.org","events:book.finished"],"settings":[{"key":"apiKey","label":"API key","type":"SECRET","required":true}]}"#
    );
}

#[test]
fn the_probe_fixture_manifest_writes_as_before() {
    let json = include_str!("../../../fixtures/probe/plugin.json");
    let manifest = Manifest::parse(json).unwrap();
    assert!(manifest.problems().is_empty());
    assert_eq!(manifest.to_json(), json.trim());
}

#[test]
fn every_rule_has_kotlins_words() {
    let json = r#"{"id":"Bad","name":" ","version":"1.0","api":2,"apiMinor":3,
        "description":"DESCRIPTION","permissions":["storage","storage","network:localhost","events:book.read","disk"],
        "settings":[{"key":"Key","label":""},{"key":"Key","label":"ok"}]}"#
        .replace("DESCRIPTION", &"d".repeat(401));
    assert_eq!(
        problems(&json),
        [
            "id must be lowercase words separated by dots or dashes",
            "name must be 1 to 60 characters",
            "version must be semantic, such as 1.2.0",
            "built for plugin API 2.3; this server provides 2.0",
            "description is limited to 400 characters",
            "unknown permission 'network:localhost'",
            "unknown permission 'events:book.read'",
            "unknown permission 'disk'",
            "permissions repeat",
            "setting key 'Key' is invalid",
            "setting 'Key' needs a label of 1 to 60 characters",
            "setting key 'Key' is invalid",
            "setting keys repeat",
        ]
    );
    let old = r#"{"id":"old.plugin","name":"Old","version":"1.0.0","api":1}"#;
    assert_eq!(problems(old), ["built for plugin API 1; this server provides 2"]);
}

#[test]
fn the_kit_refuses_unknown_missing_and_mistyped_fields() {
    let java = r#"{"id":"old.plugin","name":"Old","version":"1.0.0","api":2,"main":"old.Plugin"}"#;
    assert_eq!(
        check(java).1.problems,
        ["'main' names a Java class; a WebAssembly plugin has none, so remove it"]
    );
    let unknown = r#"{"id":"a.b","name":"A","version":"1.0.0","api":2,"icon":"x","color":"y"}"#;
    assert_eq!(
        check(unknown).1.problems,
        [
            "unknown fields 'color', 'icon'; the fields are id, name, version, api, apiMinor, description, author, permissions, settings"
        ]
    );
    assert_eq!(
        check(r#"{"id":"a.b","api":2}"#).1.problems,
        ["missing 'name', 'version'"]
    );
    let mistyped = check(r#"{"id":"a.b","name":"A","version":"1.0.0","api":"2"}"#)
        .1
        .problems;
    assert!(mistyped[0].starts_with("a field has the wrong type: "), "{mistyped:?}");
    assert_eq!(check("[]").1.problems, ["plugin.json is not a JSON object"]);
}

#[test]
fn the_kit_advises_as_a_reviewer_would() {
    let json = r#"{"id":"ab.cd","name":"A","version":"1.0.0","api":2,"description":"Sends highlights.","permissions":["network:*.example.org"]}"#;
    let (_, report) = check(json);
    assert!(report.ok());
    assert_eq!(
        report.advice,
        [
            "name the author; owners see it next to the permissions",
            "'network:*.example.org' allows every subdomain; name the exact hosts if you can",
        ]
    );
    let quiet = r#"{"id":"ab.cd","name":"A","version":"1.0.0","api":2,"author":"Me","description":"It sends things."}"#;
    assert_eq!(
        check(quiet).1.advice,
        ["the description says the plugin sends something, but it asks for no network: permission"]
    );
}

#[test]
fn the_patterns_match_kotlins_regular_expressions() {
    for (id, ok) in [
        ("ab", true),
        ("a", false),
        ("fixture.greeter", true),
        ("a1-.b", true),
        ("1a", false),
        ("ab.c.d.e.f", true),
        ("ab.c.d.e.f.g", false),
        ("ab.", false),
        ("ab..c", false),
        ("ab.1", false),
        (&format!("a{}", "b".repeat(39)), true),
        (&format!("a{}", "b".repeat(40)), false),
    ] {
        assert_eq!(manifest::id(id), ok, "id {id}");
    }
    for (version, ok) in [
        ("1.0.0", true),
        ("0.10.200", true),
        ("01.0.0", false),
        ("1.0", false),
        ("1.0.0-beta.1", true),
        ("1.0.0-", false),
        ("1.0.0-rc-1", true),
        ("1.0.0+build", false),
    ] {
        assert_eq!(manifest::version(version), ok, "version {version}");
    }
    for (host, ok) in [
        ("openlibrary.org", true),
        ("*.example.org", true),
        ("localhost", false),
        ("-a.org", false),
        ("a-.org", false),
        ("Example.org", false),
        ("127.0.0.1", true),
        ("*.*.org", false),
    ] {
        assert_eq!(manifest::host(host), ok, "host {host}");
    }
    for (key, ok) in [
        ("apiKey", true),
        ("a_1", true),
        ("Key", false),
        ("", false),
        ("k-1", false),
    ] {
        assert_eq!(manifest::setting_key(key), ok, "key {key}");
    }
}
