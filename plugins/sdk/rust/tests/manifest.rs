use serde_json::json;
use wordperch_plugin::manifest::{self, Manifest, Turn, check};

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
    assert_eq!(manifest.problems(), Vec::<String>::new());
    assert_eq!(manifest.to_json(), json.trim());
}

#[test]
fn every_rule_has_its_words() {
    let json = r#"{"id":"Bad","name":" ","version":"1.0","api":2,"apiMinor":11,
        "description":"DESCRIPTION","permissions":["storage","storage","network:localhost","events:book.read","disk"],
        "settings":[{"key":"Key","label":""},{"key":"Key","label":"ok"}]}"#
        .replace("DESCRIPTION", &"d".repeat(401));
    assert_eq!(
        problems(&json),
        [
            "id must be lowercase words separated by dots or dashes",
            "name must be 1 to 60 characters",
            "version must be semantic, such as 1.2.0",
            "built for plugin API 2.11; this server provides 2.10",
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
            "unknown fields 'color', 'icon'; the fields are id, name, version, api, apiMinor, description, author, permissions, settings, provides, service, data, reads, harness, voice, music, folders, backupStorage, facts, video"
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
fn the_patterns_match_the_manifest_regular_expressions() {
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

fn aloud(change: impl FnOnce(&mut serde_json::Value)) -> Vec<String> {
    let sample = serde_json::from_str(include_str!("../../../samples/hello-voice/plugin.json"));
    let mut manifest: serde_json::Value = sample.unwrap_or_default();
    change(&mut manifest);
    problems(&manifest.to_string())
}

#[test]
fn a_plugin_says_which_contract_service_and_data_it_uses() {
    assert_eq!(aloud(|_| {}), Vec::<String>::new());
    assert_eq!(
        aloud(|m| m["provides"] = json!([{"contract": "reading-aloud", "version": 9}])),
        ["'reading-aloud' version 9 isn't known; this WordPerch has version 1"]
    );
    assert_eq!(
        aloud(|m| m["provides"] = json!([{"contract": "singing", "version": 1}])),
        [
            "unknown contract 'singing'; the contracts are library, agent-harness, reading-aloud, voice-agent, background-music, backup-storage, facts"
        ]
    );
    assert_eq!(
        aloud(|m| m["permissions"] = json!(["network:service"])),
        ["reading-aloud needs the 'text:read' permission"]
    );
    assert_eq!(
        aloud(|m| m["permissions"] = json!(["text:read"])),
        ["service needs the 'network:service' permission"]
    );
    assert_eq!(
        aloud(|m| m["service"]["paths"] = json!(["/v1/audio", "v1/../admin", "v1/audio/"])),
        [
            "service path '/v1/audio' is invalid; write it without a leading slash, such as v1/audio/",
            "service path 'v1/../admin' is invalid; write it without a leading slash, such as v1/audio/",
        ]
    );
    assert_eq!(
        aloud(|m| {
            m.as_object_mut().unwrap().remove("data");
        }),
        ["data must say what the plugin sends, where, what is kept and who pays"]
    );
    assert_eq!(
        aloud(|m| m["apiMinor"] = json!(0)),
        ["provides, service, data, reads, harness and voice need \"apiMinor\": 1"]
    );
}

#[test]
fn a_picked_voice_in_a_terminals_files_needs_a_newer_host() {
    let shipped = include_str!("../../../contract-fixtures/wordperch-antigravity.json");
    assert_eq!(problems(shipped), Vec::<String>::new());
    let changed = |change: fn(&mut serde_json::Value)| {
        let mut json: serde_json::Value = serde_json::from_str(shipped).unwrap();
        change(&mut json);
        problems(&json.to_string())
    };
    let older = changed(|m| m["apiMinor"] = serde_json::json!(3));
    let needed = "$voice in harness.terminal.files needs \"apiMinor\": 4";
    assert!(older.iter().any(|problem| problem == needed), "{older:?}");
    let silent = changed(|m| {
        let settings = &mut m["harness"]["terminal"]["files"][".gemini/antigravity-cli/settings.json"];
        settings["voice"].as_object_mut().unwrap().remove("voice");
    });
    assert_eq!(silent.len(), 1, "{silent:?}");
    assert!(silent[0].starts_with("harness.voices needs $voice"), "{silent:?}");
}

#[test]
fn a_limit_for_tool_results_needs_a_newer_host_and_a_sensible_size() {
    let limited = |minor: i32, bytes: u32| {
        let shipped = include_str!("../../../contract-fixtures/wordperch-antigravity.json");
        let mut json: serde_json::Value = serde_json::from_str(shipped).unwrap();
        json["apiMinor"] = serde_json::json!(minor);
        json["harness"]["toolResultBytes"] = serde_json::json!(bytes);
        problems(&json.to_string())
    };
    assert_eq!(limited(6, 10_100), Vec::<String>::new());
    assert_eq!(limited(5, 10_100), ["harness.toolResultBytes needs \"apiMinor\": 6"]);
    assert_eq!(
        limited(6, 4_095),
        ["harness.toolResultBytes must be from 4096 to 1000000"]
    );
}

#[test]
fn a_voice_that_speaks_first_needs_a_newer_host_and_takes_typed_words() {
    let shipped = |minor: i32, change: fn(&mut serde_json::Value)| {
        let shipped = include_str!("../../../contract-fixtures/wordperch-realtime.json");
        let mut json: serde_json::Value = serde_json::from_str(shipped).unwrap();
        json["apiMinor"] = serde_json::json!(minor);
        change(&mut json);
        problems(&json.to_string())
    };
    assert_eq!(shipped(7, |_| {}), Vec::<String>::new());
    assert_eq!(shipped(6, |_| {}), ["opens in harness and voice needs \"apiMinor\": 7"]);
    assert_eq!(
        shipped(7, |json| json["voice"]["typed"] = false.into()),
        ["voice.opens needs voice.typed: WordPerch asks for the opening with a typed line"]
    );
}

#[test]
fn a_harness_names_its_program_and_messages_and_asks_for_nothing_else() {
    let manifest = |change: fn(&mut serde_json::Value)| {
        let mut json = serde_json::json!({"id": "home.assistant", "name": "Assistant", "version": "1.0.0", "api": 2,
            "apiMinor": 1, "description": "Runs a program.", "provides": [{"contract": "agent-harness", "version": 1}],
            "data": {"sends": "The passage", "to": "The program's service", "kept": "Not kept", "paidBy": "READER",
                "signIn": "READER"},
            "harness": {"program": "assistant", "task": {"arguments": ["run", "$toolsUrl", "$toolsToken"], "protocol": {"kind": "PROMPT"}}}});
        change(&mut json);
        problems(&json.to_string())
    };
    assert_eq!(manifest(|_| {}), Vec::<String>::new());
    assert_eq!(
        manifest(|m| m["harness"]["models"] = m["harness"]["task"].clone()),
        [
            "harness.models, terminal and ownerOnly, and sha512, files and disclosure in harness.supply, need \"apiMinor\": 2"
        ]
    );
    assert_eq!(
        manifest(|m| m["harness"]["task"]["thinking"] = serde_json::json!("SUMMARY")),
        ["thinking in harness.task, harness.conversation and voice needs \"apiMinor\": 3"]
    );
    assert_eq!(
        manifest(|m| {
            m["apiMinor"] = serde_json::json!(3);
            m["harness"]["task"]["thinking"] = serde_json::json!("SUMMARY");
        }),
        Vec::<String>::new()
    );
    let allowing = |minor: i32| {
        manifest(match minor {
            4 => |m| {
                m["apiMinor"] = serde_json::json!(4);
                m["harness"]["task"]["protocol"] =
                    serde_json::json!({"kind": "LINES", "lines": [{"id": "$allowance"}]});
            },
            _ => |m| {
                m["harness"]["task"]["protocol"] =
                    serde_json::json!({"kind": "LINES", "lines": [{"id": "$allowance"}]});
            },
        })
    };
    assert_eq!(allowing(4), Vec::<String>::new());
    assert_eq!(allowing(1), ["$allowance in a harness protocol needs \"apiMinor\": 4"]);
    assert_eq!(
        manifest(|m| {
            m["apiMinor"] = serde_json::json!(3);
            m["harness"]["account"] = m["harness"]["task"].clone();
            m["harness"]["account"]["thinking"] = serde_json::json!("FULL");
        }),
        ["harness.account.thinking means nothing; only harness.task and harness.conversation think"]
    );
    assert_eq!(
        manifest(|m| m["permissions"] = serde_json::json!(["storage"])),
        ["a harness plugin asks for no permissions or service and provides nothing else"]
    );
    assert_eq!(
        manifest(|m| m["harness"] = serde_json::Value::Null),
        ["agent-harness needs a harness section that names its program and messages"]
    );
    assert_eq!(
        manifest(|m| m["harness"]["task"]["arguments"] = serde_json::json!(["run"])),
        [
            "harness.task must connect the program to WordPerch's tools; put $toolsUrl and $toolsToken in its arguments or in a protocol.lines message"
        ]
    );
    assert_eq!(
        manifest(|m| m["harness"]["task"]["protocol"] = serde_json::json!({"kind": "LINES", "lines": [{"id": "$all"}]})),
        [
            "harness.task.protocol.lines[0] has an unknown placeholder '$all'; use $text, $number, $id, $refusal, $allowance, $action, $function, $toolsUrl or $toolsToken"
        ]
    );
}

#[test]
fn a_voice_plugin_names_its_path_and_messages_and_asks_for_nothing_else() {
    let manifest = |change: fn(&mut serde_json::Value)| {
        let mut json = json!({"id": "home.voice", "name": "Home voice", "version": "1.0.0", "api": 2, "apiMinor": 1,
            "description": "Talks through your server.", "permissions": ["network:service", "text:read"],
            "provides": [{"contract": "voice-agent", "version": 1}],
            "settings": [{"key": "model", "label": "Model"}],
            "service": {"label": "Voice service", "paths": ["talk"]},
            "data": {"sends": "Your voice and the passage", "to": "Your server", "kept": "Not kept",
                "paidBy": "NOBODY", "signIn": "NONE"},
            "voice": {"path": "talk", "modelQuery": "model", "typed": true,
                "protocol": {"kind": "LINES", "lines": [{"say": "$text"}]}}});
        change(&mut json);
        problems(&json.to_string())
    };
    assert_eq!(manifest(|_| {}), Vec::<String>::new());
    assert_eq!(
        manifest(|m| m["permissions"] = json!(["network:service", "text:read", "storage"])),
        ["a voice plugin asks for 'network:service' and 'text:read' only, and provides nothing else"]
    );
    assert_eq!(
        manifest(|m| m["voice"]["path"] = json!("admin")),
        ["voice.path 'admin' must be one of service.paths"]
    );
    assert_eq!(
        manifest(|m| m["settings"] = json!([{"key": "secret", "label": "Secret"}])),
        ["a voice plugin's only setting is 'model', used with voice.modelQuery and without voice.agents"]
    );
    let several = json!([{"id": "guide", "name": "Guide"}, {"id": "tutor", "name": "Tutor"}]);
    let mut offers = json!({"id": "home.voice", "name": "Home voice", "version": "1.0.0", "api": 2, "apiMinor": 1,
        "description": "Talks through your server.", "permissions": ["network:service", "text:read"],
        "provides": [{"contract": "voice-agent", "version": 1}],
        "service": {"label": "Voice service", "paths": ["talk"]},
        "data": {"sends": "Your voice and the passage", "to": "Your server", "kept": "Not kept",
            "paidBy": "NOBODY", "signIn": "NONE"},
        "voice": {"path": "talk", "provider": "Harbor", "agents": several, "modelQuery": "agent",
            "protocol": {"kind": "LINES", "lines": [{"say": "$text"}]}}});
    assert_eq!(problems(&offers.to_string()), Vec::<String>::new());
    offers["settings"] = json!([{"key": "model", "label": "Model"}]);
    assert_eq!(
        problems(&offers.to_string()),
        ["a voice plugin's only setting is 'model', used with voice.modelQuery and without voice.agents"]
    );
    assert_eq!(
        manifest(|m| m["voice"] = serde_json::Value::Null),
        ["voice-agent needs a voice section that names its path and messages"]
    );
}

#[test]
fn a_music_plugin_can_ask_for_nothing_that_tells_what_is_read() {
    let changed = |field: &str, value: serde_json::Value| {
        let sample = include_str!("../../../samples/hello-music/plugin.json");
        let mut json: serde_json::Value = serde_json::from_str(sample).expect("the sample");
        json[field] = value;
        problems(&json.to_string())
    };
    let fine = json!(["network:service", "network:music.example.com", "storage"]);
    assert_eq!(changed("permissions", fine), Vec::<String>::new());
    let refused = "a music plugin asks for 'storage', 'folders:read' and 'network:' permissions only, and provides nothing else, because it never learns what is read";
    for permission in [
        "library:read",
        "text:read",
        "library:provide",
        "library:write",
        "events:chapter.completed",
        "events:book.finished",
        "events:note.created",
    ] {
        assert_eq!(
            changed("permissions", json!(["network:service", permission])),
            [refused],
            "{permission}"
        );
    }
    for contract in ["library", "agent-harness", "reading-aloud", "voice-agent"] {
        let both = json!([{"contract": "background-music", "version": 1}, {"contract": contract, "version": 1}]);
        assert!(changed("provides", both).iter().any(|one| one == refused), "{contract}");
    }
}

#[test]
fn folders_are_asked_for_with_the_words_the_owner_reads() {
    let manifest = |minor: u32, permissions: &str, folders: &str| {
        format!(
            r#"{{"id":"my-files","name":"Files","version":"1.0.0","api":2,"apiMinor":{minor},
            "permissions":[{permissions}],"folders":{folders}}}"#
        )
    };
    let label = r#"{"label":"Photo folders","help":"Choose where your photos are."}"#;
    assert_eq!(problems(&manifest(4, r#""folders:read""#, label)), [""; 0]);
    for (minor, permissions, folders, told) in [
        (
            3,
            r#""folders:read""#,
            label,
            "folders and 'folders:read' need \"apiMinor\": 4",
        ),
        (4, r#""storage""#, label, "folders needs the 'folders:read' permission"),
        (
            4,
            r#""folders:read""#,
            "null",
            "'folders:read' needs a folders section that says what they are for",
        ),
        (
            4,
            r#""folders:read""#,
            r#"{"label":" "}"#,
            "folders.label must be 1 to 60 characters, such as Music folders",
        ),
    ] {
        assert_eq!(problems(&manifest(minor, permissions, folders)), [told]);
    }
    let long = format!(r#"{{"label":"Photos","help":"{}"}}"#, "h".repeat(401));
    assert_eq!(
        problems(&manifest(4, r#""folders:read""#, &long)),
        ["folders.help is limited to 400 characters"]
    );
}

#[test]
fn a_storage_plugin_is_given_the_owners_storage_and_nothing_else() {
    let sample = include_str!("../../../samples/hello-storage/plugin.json");
    assert_eq!(problems(sample), Vec::<String>::new());
    let changed = |field: &str, value: serde_json::Value| {
        let mut json: serde_json::Value = serde_json::from_str(sample).expect("the sample");
        json[field] = value;
        problems(&json.to_string())
    };
    let refused = "a storage plugin asks for 'network:service' only, has no service section or settings and provides nothing else, because the owner enters the storage's address and key with the backups";
    for (field, value) in [
        ("permissions", json!([])),
        ("permissions", json!(["network:service", "storage"])),
        ("permissions", json!(["network:service", "network:elsewhere.example"])),
        ("settings", json!([{"key": "region", "label": "Region"}])),
        (
            "provides",
            json!([{"contract": "backup-storage", "version": 1}, {"contract": "library", "version": 1}]),
        ),
    ] {
        assert!(changed(field, value).iter().any(|one| one == refused), "{field}");
    }
    assert_eq!(
        changed("apiMinor", json!(2)),
        ["backupStorage and 'backup-storage' need \"apiMinor\": 3"]
    );
    let unsaid = "backup-storage needs a backupStorage section that says how requests are signed".to_owned();
    assert!(changed("backupStorage", json!(null)).contains(&unsaid));
    let nothing = changed("provides", json!([]));
    assert!(
        nothing.contains(&"backupStorage needs 'backup-storage' in provides".to_owned()),
        "{nothing:?}"
    );
}

#[test]
fn a_storage_plugin_may_only_touch_the_file_it_was_asked_about() {
    const FILE: &str = "wordperch-backups/a/books/b";
    for turn in [
        Turn::Store,
        Turn::Begin,
        Turn::Add,
        Turn::Finish,
        Turn::Read,
        Turn::GiveUp,
        Turn::Delete,
    ] {
        for other in [
            "",
            "wordperch-backups/a/books/c",
            "wordperch-backups/a/books/b/c",
            "holiday.jpg",
        ] {
            for method in ["GET", "HEAD", "PUT", "POST", "DELETE"] {
                assert!(turn.allows(FILE, method, other).is_err(), "{turn:?} {method} {other}");
            }
        }
        let deletes = matches!(turn, Turn::Delete | Turn::GiveUp);
        assert_eq!(turn.allows(FILE, "DELETE", FILE).is_ok(), deletes, "{turn:?}");
        let writes = matches!(turn, Turn::Store | Turn::Begin | Turn::Add | Turn::Finish);
        assert_eq!(turn.allows(FILE, "PUT", FILE).is_ok(), writes, "{turn:?}");
        assert!(turn.allows("holiday.jpg", "GET", "holiday.jpg").is_err());
    }
    for turn in [Turn::List, Turn::Unfinished] {
        assert!(turn.allows("wordperch-backups/a/", "GET", "").is_ok());
        assert!(turn.allows("wordperch-backups/a/", "DELETE", "").is_err());
        assert!(turn.allows("wordperch-backups/a/", "GET", FILE).is_err());
        assert!(turn.allows("", "GET", "").is_err());
    }
}
