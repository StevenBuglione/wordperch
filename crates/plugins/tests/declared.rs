#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use serde_json::{Value, json};
use wordperch_plugins::manifest::Manifest;

type Case<'a> = (fn(&mut Value), &'a str);

fn problems(manifest: &Value) -> Vec<String> {
    serde_json::from_value::<Manifest>(manifest.clone())
        .expect("a manifest")
        .problems()
}

fn each_found(good: &Value, cases: &[Case<'_>]) {
    assert_eq!(problems(good), Vec::<String>::new());
    for (edit, problem) in cases {
        let mut manifest = good.clone();
        edit(&mut manifest);
        let found = problems(&manifest);
        assert!(found.iter().any(|one| one.contains(problem)), "{problem}: {found:?}");
    }
}

fn data() -> Value {
    json!({"sends": "Names", "to": "The source", "kept": "Nothing", "paidBy": "NOBODY", "signIn": "NONE"})
}

fn plugin(rest: &Value) -> Value {
    let mut manifest = json!({"id": "a-plugin", "name": "A plugin", "version": "1.0.0", "api": 2, "apiMinor": 9});
    let fields = manifest.as_object_mut().expect("an object");
    fields.extend(rest.as_object().expect("an object").clone());
    manifest
}

fn aloud() -> Value {
    plugin(&json!({
        "permissions": ["network:service", "text:read"],
        "provides": [{"contract": "reading-aloud", "version": 1}],
        "service": {"label": "Speech service", "paths": ["v1/audio/", "v1/models"]},
        "data": data(),
    }))
}

#[test]
fn a_plugin_that_calls_a_service_names_it_its_paths_and_what_it_sends() {
    each_found(
        &aloud(),
        &[
            (|m| m["apiMinor"] = json!(0), "need \"apiMinor\": 1"),
            (|m| m["service"]["label"] = json!(" "), "service.label must be 1 to 60"),
            (
                |m| m["service"]["help"] = json!("h".repeat(401)),
                "service.help is limited",
            ),
            (|m| m["service"]["paths"] = json!([]), "service.paths must list 1 to 20"),
            (
                |m| m["service"]["paths"] = json!(["/v1"]),
                "service path '/v1' is invalid",
            ),
            (
                |m| m["service"]["paths"] = json!(["v1/../admin"]),
                "service path 'v1/../admin' is invalid",
            ),
            (
                |m| m["permissions"] = json!(["text:read"]),
                "service needs the 'network:service' permission",
            ),
            (|m| m["service"] = Value::Null, "needs a service section"),
            (|m| m["data"] = Value::Null, "data must say what the plugin sends"),
            (|m| m["data"]["sends"] = json!(""), "data.sends must be 1 to 200"),
            (|m| m["data"]["to"] = json!("t".repeat(201)), "data.to must be 1 to 200"),
            (|m| m["data"]["kept"] = json!(" "), "data.kept must be 1 to 200"),
            (
                |m| m["permissions"] = json!(["network:service"]),
                "needs the 'text:read' permission",
            ),
            (|m| m["reads"] = json!(["books"]), "reads is only for library plugins"),
            (|m| m["reads"] = json!(["../books"]), "reads path '../books' is invalid"),
        ],
    );
}

#[test]
fn a_service_is_asked_only_for_the_paths_the_owner_saw() {
    let manifest: Manifest = serde_json::from_value(aloud()).expect("a manifest");
    let service = manifest.service.expect("a service");
    for path in ["v1/audio/speech", "v1/models", "v1/models?all=1"] {
        assert!(service.allows(path), "{path}");
    }
    for path in ["v1/models/other", "v1/audio", "v2/audio/speech", "", "?v1/models"] {
        assert!(!service.allows(path), "{path}");
    }
}

#[test]
fn a_contract_is_known_offered_in_a_known_version_and_named_once() {
    each_found(
        &aloud(),
        &[
            (
                |m| m["provides"][0]["contract"] = json!("mind-reading"),
                "unknown contract 'mind-reading'",
            ),
            (
                |m| m["provides"][0]["version"] = json!(2),
                "'reading-aloud' version 2 isn't known",
            ),
            (
                |m| m["provides"][0]["version"] = json!(0),
                "'reading-aloud' version 0 isn't known",
            ),
            (
                |m| m["provides"] = json!([m["provides"][0], m["provides"][0]]),
                "'reading-aloud' is listed twice",
            ),
            (
                |m| m["provides"][0]["contract"] = json!("agent-harness"),
                "agent-harness needs a harness section",
            ),
            (
                |m| m["provides"][0]["contract"] = json!("voice-agent"),
                "voice-agent needs a voice section",
            ),
            (
                |m| m["provides"][0]["contract"] = json!("background-music"),
                "background-music needs a music section",
            ),
            (
                |m| m["provides"][0]["contract"] = json!("facts"),
                "needs a facts section",
            ),
            (
                |m| m["provides"][0]["contract"] = json!("backup-storage"),
                "backup-storage needs a backupStorage section",
            ),
        ],
    );
}

#[test]
fn a_plugin_that_reads_folders_says_what_they_are_for() {
    let good =
        plugin(&json!({"permissions": ["folders:read"], "folders": {"label": "Music folders", "help": "Songs"}}));
    each_found(
        &good,
        &[
            (|m| m["apiMinor"] = json!(3), "need \"apiMinor\": 4"),
            (
                |m| m["permissions"] = json!([]),
                "folders needs the 'folders:read' permission",
            ),
            (|m| m["folders"] = Value::Null, "needs a folders section"),
            (|m| m["folders"]["label"] = json!(""), "folders.label must be 1 to 60"),
            (
                |m| m["folders"]["help"] = json!("h".repeat(401)),
                "folders.help is limited",
            ),
        ],
    );
}

fn source() -> Value {
    plugin(&json!({
        "permissions": ["network:catalogue.example.org"],
        "settings": [{"key": "token", "label": "Key", "type": "SECRET"}],
        "provides": [{"contract": "facts", "version": 1}],
        "facts": {
            "people": {"reads": ["own-author"], "supplies": ["biography"], "languages": ["en"]},
            "books": {"finds": true, "supplies": ["title"]},
            "perMinute": 60, "perDay": 1000,
            "key": {"setting": "token", "host": "catalogue.example.org", "header": "Authorization", "before": "Bearer "},
        },
        "data": data(),
    }))
}

#[test]
fn a_source_of_facts_says_what_it_looks_up_and_supplies() {
    each_found(
        &source(),
        &[
            (|m| m["apiMinor"] = json!(7), "facts needs \"apiMinor\": 8"),
            (|m| m["provides"] = json!([]), "facts needs 'facts' in provides"),
            (
                |m| m["facts"] = json!({"perMinute": 60}),
                "facts needs people, books or both",
            ),
            (
                |m| m["facts"]["people"]["reads"] = json!([]),
                "facts.people needs reads",
            ),
            (
                |m| m["facts"]["people"]["reads"] = json!(vec!["isbn"; 21]),
                "facts.people.reads lists at most 20",
            ),
            (
                |m| m["facts"]["people"]["reads"] = json!(["ISBN 13"]),
                "facts.people.reads has 'ISBN 13'",
            ),
            (
                |m| m["facts"]["books"]["supplies"] = json!([]),
                "facts.books.supplies must list",
            ),
            (
                |m| m["facts"]["books"]["supplies"] = json!(["biography"]),
                "facts.books.supplies has 'biography'",
            ),
            (
                |m| m["facts"]["people"]["supplies"] = json!(["portrait"]),
                "facts.people.languages says which languages",
            ),
            (
                |m| m["facts"]["people"]["languages"] = json!(["English"]),
                "facts.people.languages has 'English'",
            ),
        ],
    );
}

#[test]
fn a_source_of_facts_has_a_pace_and_sends_its_key_to_one_named_host() {
    let one_place = "facts.key names a header";
    each_found(
        &source(),
        &[
            (
                |m| m["facts"]["perMinute"] = json!(0),
                "facts.perMinute must be 1 to 600",
            ),
            (
                |m| m["facts"]["perMinute"] = json!(601),
                "facts.perMinute must be 1 to 600",
            ),
            (|m| m["facts"]["perDay"] = json!(0), "facts.perDay must be 1 to 1000000"),
            (|m| m["permissions"] = json!([]), "facts needs a 'network:' permission"),
            (
                |m| m["facts"]["key"]["setting"] = json!("other"),
                "facts.key.setting 'other'",
            ),
            (|m| m["settings"][0]["type"] = json!("TEXT"), "must have type SECRET"),
            (
                |m| m["facts"]["key"]["host"] = json!("elsewhere.example"),
                "facts.key.host 'elsewhere.example'",
            ),
            (
                |m| {
                    m["permissions"] = json!(["network:*.example.org"]);
                    m["facts"]["key"]["host"] = json!("*.example.org");
                },
                "facts.key.host '*.example.org'",
            ),
            (|m| m["facts"]["key"]["query"] = json!("api_key"), one_place),
            (|m| m["facts"]["key"]["header"] = Value::Null, one_place),
            (|m| m["facts"]["key"]["header"] = json!("X Key"), one_place),
            (|m| m["facts"]["key"]["before"] = json!("Bearer\n"), one_place),
            (|m| m["facts"]["key"]["before"] = json!("b".repeat(21)), one_place),
        ],
    );
    let mut query = source();
    query["facts"]["key"] = json!({"setting": "token", "host": "catalogue.example.org", "query": "api_key"});
    assert_eq!(problems(&query), Vec::<String>::new());
}
