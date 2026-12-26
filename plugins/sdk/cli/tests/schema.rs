use serde_json::{Value, json};
use wordperch_plugin::manifest::{
    self, API_MAJOR, API_MINOR, FIELDS, Manifest, MusicCapability, MusicControl, MusicList, MusicPlays,
};

fn schema() -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../../tools/plugin-kit/plugin.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(serde_json::from_str(&std::fs::read_to_string(&path)?)?)
}

#[test]
fn the_fields_are_the_sdks() {
    let schema = schema().expect("the schema");
    assert_eq!(
        schema["additionalProperties"],
        json!(false),
        "the kit refuses unknown fields"
    );
    let properties: Vec<&str> = schema["properties"]
        .as_object()
        .expect("properties")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(properties, FIELDS);
    assert_eq!(schema["properties"]["api"]["const"], json!(API_MAJOR));
    let required: Vec<&str> = schema["required"]
        .as_array()
        .expect("required")
        .iter()
        .map(|field| field.as_str().expect("text"))
        .collect();
    let full = json!({"id": "anki-export", "name": "Anki export", "version": "1.0.0", "api": 2, "apiMinor": 1,
        "description": "Sends your highlights to Anki.", "author": "A reader", "permissions": ["storage"],
        "settings": [{"key": "deck", "label": "Deck"}], "provides": [], "service": null, "data": null, "reads": [], "harness": null, "voice": null, "music": null, "video": null, "folders": null, "backupStorage": null, "facts": null});
    assert_eq!(manifest::check(&full.to_string()).1.problems, Vec::<String>::new());
    for field in FIELDS {
        let mut without = full.clone();
        without.as_object_mut().expect("an object").remove(field);
        assert_eq!(
            Manifest::parse(&without.to_string()).is_err(),
            required.contains(&field),
            "{field}"
        );
    }
}

fn keys(value: &Value) -> Vec<&str> {
    let object = value.as_object().into_iter().flatten();
    object.map(|(name, _)| name.as_str()).collect()
}

fn optional(schema: &Value) -> Vec<&str> {
    let required = schema["required"].as_array().into_iter().flatten();
    let required: Vec<&str> = required.filter_map(Value::as_str).collect();
    let properties = keys(&schema["properties"]);
    properties.into_iter().filter(|name| !required.contains(name)).collect()
}

#[test]
fn a_harness_section_has_the_fields_the_sdk_reads() {
    let schema = schema().expect("the schema");
    let harness = &schema["properties"]["harness"];
    let sample = include_str!("../../../samples/hello-agent/plugin.json");
    let mut manifest: Value = serde_json::from_str(sample).expect("the sample");
    manifest["apiMinor"] = json!(7);
    let given = &mut manifest["harness"];
    given["conversation"] = given["task"].clone();
    let mut told = given["task"].clone();
    told.as_object_mut().expect("an object").remove("thinking");
    given["account"] = told.clone();
    given["models"] = told;
    given["conversation"]["arguments"] = json!(["talk", ["--voice", "$voice"]]);
    given["voices"] = json!([{"id": "calm", "name": "Calm", "description": "Steady and warm"}]);
    let supply = &mut given["supply"];
    supply["versionArguments"] = json!(["version"]);
    supply["archiveMember"] = json!("agent");
    supply["environment"] = json!({"AGENT_QUIET": "1"});
    supply["signIn"] = json!({"kind": "DEVICE_CODE", "arguments": ["login"], "host": "auth.example.com"});
    supply["signOut"] = json!(["logout"]);
    supply["files"] = json!({".agent/settings.json": {"quiet": true}});
    supply["disclosure"] = json!({"adultsOnly": true, "points": ["Example keeps what you send."],
        "manage": "https://example.com/apps"});
    let given = &mut manifest["harness"];
    given["supply"]["question"] = json!({"points": ["Example warns that programs make mistakes."],
        "links": [{"label": "Terms", "address": "https://example.com/terms"}],
        "choice": {"label": "Share", "about": "Example keeps what you say.", "reach": "It applies everywhere."}});
    given["terminal"] = json!({
        "keys": {"start": "/talk\r", "stop": "/quiet\r"},
        "status": {"command": "agent-status", "state": "/state", "version": "/version", "asking": "/asking",
            "transcript": "/transcript"},
        "phrases": {"started": ["Listening now"], "stopped": ["Voice is off"], "refused": ["Voice isn't here"]},
        "pages": [{"name": "terms", "shows": ["Terms"], "press": "enter", "box": {"text": "I agree", "ticked": "[x]",
            "hint": "enter Toggle", "toggle": "enter", "focus": ">", "moves": ["down"], "button": "[Done]",
            "others": ["[Back]"]}}],
        "record": ["parec"], "play": ["paplay"], "patienceSeconds": 8, "environment": {"AGENT_VOICE": "1"},
        "files": {".agent/tools.json": {"url": "$toolsUrl", "token": "$toolsToken"}},
        "rules": ".agent/RULES.md"});
    given["toolResultBytes"] = json!(20_000);
    given["ownerOnly"] = json!({"reason": "Its terms don't cover this.", "points": ["Example may end your access."]});
    assert_eq!(manifest::check(&manifest.to_string()).1.problems, Vec::<String>::new());
    manifest["harness"]["opens"] = json!(true);
    let kept = serde_json::to_value(Manifest::parse(&manifest.to_string()).expect("a manifest")).expect("JSON");
    for part in [
        "",
        "/supply",
        "/supply/limits",
        "/supply/disclosure",
        "/supply/question",
        "/supply/question/choice",
        "/task",
        "/terminal",
        "/terminal/status",
        "/terminal/phrases",
        "/ownerOnly",
    ] {
        let section = part
            .split('/')
            .skip(1)
            .fold(harness, |at, name| &at["properties"][name]);
        let section = if part.is_empty() { harness } else { section };
        let ours = kept.pointer(&format!("/harness{part}")).expect("the section");
        let sorted = |mut names: Vec<String>| {
            names.sort();
            names
        };
        let owned = |names: Vec<&str>| sorted(names.into_iter().map(str::to_owned).collect());
        assert_eq!(owned(keys(ours)), owned(keys(&section["properties"])), "harness{part}");
        for name in optional(section) {
            let mut without = manifest.clone();
            let target = without.pointer_mut(&format!("/harness{part}")).expect("the section");
            target.as_object_mut().expect("an object").remove(name);
            assert!(Manifest::parse(&without.to_string()).is_ok(), "harness{part}/{name}");
        }
    }
}

#[test]
fn a_music_section_names_what_the_sdk_knows() {
    let schema = schema().expect("the schema");
    let today = schema["properties"]["apiMinor"]["description"].as_str().expect("text");
    assert!(today.contains(&format!("Today's is {API_MINOR}.")), "{today}");
    let music = &schema["properties"]["music"];
    let named = |field: &str| music["properties"][field]["items"]["enum"].as_array().expect("names");
    let full = json!({"plays": named("plays"), "lists": named("lists"), "searches": true,
        "capabilities": named("capabilities"), "controls": named("controls")});
    let mut manifest: Value =
        serde_json::from_str(include_str!("../../../samples/hello-remote/plugin.json")).expect("the sample");
    manifest["music"] = full.clone();
    manifest["author"] = json!("A reader");
    let report = manifest::check(&manifest.to_string()).1;
    assert_eq!(
        (report.problems, report.advice),
        (Vec::<String>::new(), Vec::<String>::new())
    );
    let spec = Manifest::parse(&manifest.to_string())
        .expect("a manifest")
        .music
        .expect("music");
    assert!(!spec.plays.contains(&MusicPlays::Unknown) && !spec.lists.contains(&MusicList::Unknown));
    assert!(!spec.capabilities.contains(&MusicCapability::Unknown) && !spec.controls.contains(&MusicControl::Unknown));
    assert_eq!((spec.capabilities.len(), spec.controls.len()), (3, 8));
    assert_eq!(
        keys(&serde_json::to_value(&spec).expect("JSON")).len(),
        keys(&full).len()
    );
}
