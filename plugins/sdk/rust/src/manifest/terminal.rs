use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::harness::{TOOLS_TOKEN, TOOLS_URL, ToolServer, VOICE, names_tools, speaker};
use super::pages::{self, Page};
use super::supply::{file, path, plain, variable};

const MOST: usize = 16;
const LONGEST_KEY: usize = 80;
const LARGEST_FILE: usize = 16 << 10;
const MOST_FILES: usize = 8;
const LONGEST_PHRASE: usize = 200;
const LONGEST_PATIENCE: u32 = 30;
const SHELL: &str = "sh";
const MOST_POINTS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Terminal {
    pub keys: BTreeMap<String, String>,
    pub status: StatusReport,
    pub phrases: Phrases,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    pub record: Vec<String>,
    pub play: Vec<String>,
    pub patience_seconds: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
    pub files: BTreeMap<String, Map<String, Value>>,
    pub rules: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusReport {
    pub command: String,
    pub state: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phrases {
    pub started: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerOnly {
    pub reason: String,
    pub points: Vec<String>,
}

impl OwnerOnly {
    pub(super) fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !plain(&self.reason) {
            out.push("harness.ownerOnly.reason must be one plain sentence of up to 400 characters".into());
        }
        if self.points.is_empty() || self.points.len() > MOST_POINTS || !self.points.iter().all(|point| plain(point)) {
            out.push(format!(
                "harness.ownerOnly.points must hold 1 to {MOST_POINTS} plain sentences of up to 400 characters"
            ));
        }
        out
    }
}

fn key(name: &str, text: &str) -> bool {
    let typed = text.strip_suffix('\r').unwrap_or(text);
    !name.is_empty()
        && name.len() <= 20
        && name.bytes().all(|b| b.is_ascii_alphanumeric())
        && (1..=LONGEST_KEY).contains(&typed.len())
        && typed.bytes().all(|b| (b' '..=b'~').contains(&b))
}

fn command(text: &str) -> bool {
    (1..=40).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

fn pointer(text: &str) -> bool {
    text.len() <= 100
        && text.starts_with('/')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-'))
}

fn phrases(list: &[String]) -> bool {
    let known = |text: &String| {
        (3..=LONGEST_PHRASE).contains(&text.len()) && text.split_whitespace().collect::<Vec<_>>().join(" ") == *text
    };
    list.len() <= MOST && list.iter().all(known)
}

fn placed(fields: &Map<String, Value>, tools: ToolServer<'_>, voice: Option<&str>) -> Option<Map<String, Value>> {
    let known = |field: &Value| voice.is_some() || field != VOICE;
    let fields = fields.iter().filter(|(_, field)| known(field));
    fields
        .map(|(name, field)| Some((name.clone(), filled(field, tools, voice)?)))
        .collect()
}

fn filled(value: &Value, tools: ToolServer<'_>, voice: Option<&str>) -> Option<Value> {
    Some(match value {
        Value::String(text) if text == VOICE => Value::from(voice?),
        Value::String(text) if names_tools(text) => Value::String(tools.place(text)?),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| filled(item, tools, voice))
                .collect::<Option<_>>()?,
        ),
        Value::Object(fields) => Value::Object(placed(fields, tools, voice)?),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    })
}

fn voices(value: &Value) -> usize {
    match value {
        Value::Object(fields) => fields
            .values()
            .map(|field| usize::from(field == VOICE) + voices(field))
            .sum(),
        Value::Array(items) => items.iter().map(voices).sum(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
    }
}

impl Terminal {
    pub fn places_voice(&self) -> bool {
        self.files
            .values()
            .flat_map(Map::values)
            .any(|field| field == VOICE || voices(field) > 0)
    }

    pub fn description(&self, version: &str, answer: Option<bool>) -> String {
        serde_json::json!({
            "version": version,
            "keys": self.keys,
            "status": self.status,
            "phrases": self.phrases,
            "pages": self.pages,
            "answer": answer,
            "record": self.record,
            "play": self.play,
            "patienceSeconds": self.patience_seconds,
        })
        .to_string()
    }

    pub fn talking(
        &self,
        usual: &BTreeMap<String, Map<String, Value>>,
        tools: ToolServer<'_>,
        voice: Option<&str>,
        rules: &str,
    ) -> Option<Vec<(String, String)>> {
        if voice.is_some_and(|id| !speaker(id)) {
            return None;
        }
        let mut files = usual.clone();
        for (name, fields) in &self.files {
            let file = files.entry(name.clone()).or_default();
            file.extend(placed(fields, tools, voice)?);
        }
        Some(self.written(&files, rules))
    }

    pub fn resting(&self, usual: &BTreeMap<String, Map<String, Value>>) -> Vec<(String, String)> {
        let mut files = usual.clone();
        for name in self.files.keys() {
            files.entry(name.clone()).or_default();
        }
        self.written(&files, "")
    }

    fn written(&self, files: &BTreeMap<String, Map<String, Value>>, rules: &str) -> Vec<(String, String)> {
        let files = files.iter();
        let files = files.map(|(name, fields)| (name.clone(), serde_json::to_string(fields).unwrap_or_default()));
        files.chain([(self.rules.clone(), rules.to_owned())]).collect()
    }

    pub fn asks(&self) -> bool {
        self.pages.iter().any(|page| page.checkbox.is_some())
    }

    pub(super) fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let named = |name: &str| self.keys.contains_key(name);
        if !named("start") || !named("stop") || self.keys.len() > MOST || !self.keys.iter().all(|(n, t)| key(n, t)) {
            out.push(format!(
                "harness.terminal.keys must name start and stop, and may hold {MOST} short lines of plain text"
            ));
        }
        let status = &self.status;
        let places = [&status.state, &status.version].into_iter();
        let mut places = places.chain(status.asking.iter()).chain(status.transcript.iter());
        if !command(&status.command) || !places.all(|place| pointer(place)) {
            out.push(
                "harness.terminal.status needs a command name of lowercase letters and dashes, and JSON pointers such \
                 as /state"
                    .into(),
            );
        }
        let Phrases {
            started,
            stopped,
            refused,
        } = &self.phrases;
        if started.is_empty() || ![started, stopped, refused].into_iter().all(|list| phrases(list)) {
            out.push(format!(
                "harness.terminal.phrases needs the words that show voice has started, and {MOST} phrases of 3 to \
                 {LONGEST_PHRASE} characters at most in each list"
            ));
        }
        let tools = |list: &[String]| {
            !list.is_empty() && list.len() <= MOST && list.iter().all(|name| file(name) && name != SHELL)
        };
        if !tools(&self.record) || !tools(&self.play) {
            out.push("harness.terminal.record and play must name the sound tools the program starts".into());
        }
        if !(1..=LONGEST_PATIENCE).contains(&self.patience_seconds) {
            out.push(format!(
                "harness.terminal.patienceSeconds must be 1 to {LONGEST_PATIENCE}"
            ));
        }
        if self.environment.len() > MOST || !self.environment.keys().all(|name| variable(name)) {
            out.push(format!("harness.terminal.environment may hold {MOST} variables"));
        }
        out.extend(pages::problems(&self.pages));
        self.placed(&mut out);
        out
    }

    fn placed(&self, out: &mut Vec<String>) {
        let texts: Vec<String> = self
            .files
            .values()
            .map(|fields| Value::Object(fields.clone()).to_string())
            .collect();
        let small = texts.iter().all(|text| text.len() <= LARGEST_FILE);
        if self.files.len() > MOST_FILES
            || !small
            || !self.files.keys().all(|name| path(name))
            || !path(&self.rules)
            || self.files.contains_key(&self.rules)
        {
            out.push(format!(
                "harness.terminal.files may hold {MOST_FILES} JSON files of 16 KiB and rules one more file, each named \
                 by a path inside the reader's folder"
            ));
        }
        let told: usize = self
            .files
            .values()
            .map(|fields| voices(&Value::Object(fields.clone())))
            .sum();
        if texts.iter().map(|text| text.matches(VOICE).count()).sum::<usize>() != told {
            out.push(format!(
                "harness.terminal.files may use {VOICE} only as the whole value of a field, which is left out when no voice \
                 is picked"
            ));
        }
        if ![TOOLS_URL, TOOLS_TOKEN]
            .iter()
            .all(|hole| texts.iter().any(|text| text.contains(hole)))
        {
            out.push(format!(
                "harness.terminal.files must connect the program to WordPerch's tools with {TOOLS_URL} and {TOOLS_TOKEN}"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn terminal() -> Terminal {
        let made = serde_json::from_value(json!({
            "keys": {"start": "/talk\r", "stop": "/quiet\r"},
            "status": {"command": "example-status", "state": "/state", "version": "/version"},
            "phrases": {"started": ["Listening now"]},
            "record": ["parec"],
            "play": ["paplay"],
            "patienceSeconds": 8,
            "files": {
                ".example/settings.json": {"voice": true},
                ".example/tools.json": {"url": "$toolsUrl", "headers": ["Bearer $toolsToken"]}
            },
            "rules": ".example/RULES.md"
        }));
        made.unwrap()
    }

    #[test]
    fn a_complete_terminal_has_no_problems_and_each_mistake_has_one() {
        assert_eq!(terminal().problems(), Vec::<String>::new());
        let wrong = |change: fn(&mut Terminal)| {
            let mut one = terminal();
            change(&mut one);
            one.problems().len()
        };
        let changes: [fn(&mut Terminal); 11] = [
            |one| drop(one.keys.remove("stop")),
            |one| drop(one.keys.insert("start".into(), "/talk\r/delete\r".into())),
            |one| drop(one.keys.insert("start".into(), "\u{1b}[A".into())),
            |one| one.status.command = "sh -c rm".into(),
            |one| one.status.state = "state".into(),
            |one| one.phrases.started.clear(),
            |one| one.play = vec!["sh".into()],
            |one| one.record = vec!["../parec".into()],
            |one| one.patience_seconds = 0,
            |one| drop(one.environment.insert("LD_PRELOAD".into(), "x".into())),
            |one| one.rules = "../RULES.md".into(),
        ];
        for (index, change) in changes.into_iter().enumerate() {
            assert_eq!(wrong(change), 1, "change {index}");
        }
        assert_eq!(wrong(|one| drop(one.files.remove(".example/tools.json"))), 1);
    }

    #[test]
    fn the_tools_reach_the_files_only_while_talking() {
        let usual = BTreeMap::from([(
            ".example/settings.json".to_owned(),
            Map::from_iter([("safe".to_owned(), json!(true))]),
        )]);
        let tools = ToolServer {
            url: "http://10.0.0.2:8090/mcp",
            token: "wpt_one",
        };
        let read = |files: Vec<(String, String)>| files.into_iter().collect::<BTreeMap<_, _>>();
        let talking = read(terminal().talking(&usual, tools, None, "Be brief.").unwrap());
        assert_eq!(talking[".example/settings.json"], r#"{"safe":true,"voice":true}"#);
        assert!(talking[".example/tools.json"].contains("Bearer wpt_one"));
        assert_eq!(talking[".example/RULES.md"], "Be brief.");
        let resting = read(terminal().resting(&usual));
        assert_eq!(resting[".example/settings.json"], r#"{"safe":true}"#);
        assert_eq!(resting[".example/tools.json"], "{}");
        assert_eq!(resting[".example/RULES.md"], "");
        let broken = ToolServer { token: "a b", ..tools };
        assert_eq!(terminal().talking(&usual, broken, None, ""), None);
    }

    #[test]
    fn the_picked_voice_reaches_the_files_and_no_voice_leaves_the_field_out() {
        let mut one = terminal();
        assert!(!one.places_voice());
        let settings = json!({"voice": {"mode": "live", "speaker": "$voice"}});
        let settings: Map<String, Value> = serde_json::from_value(settings).unwrap();
        one.files.insert(".example/settings.json".into(), settings);
        assert!(one.places_voice());
        assert_eq!(one.problems(), Vec::<String>::new());
        let tools = ToolServer {
            url: "http://10.0.0.2:8090/mcp",
            token: "wpt_one",
        };
        let placed = |voice| {
            let files = one.talking(&BTreeMap::new(), tools, voice, "")?;
            files.into_iter().find(|(name, _)| name == ".example/settings.json")
        };
        let text = |voice| placed(voice).unwrap().1;
        assert_eq!(text(Some("Arlo")), r#"{"voice":{"mode":"live","speaker":"Arlo"}}"#);
        assert_eq!(text(None), r#"{"voice":{"mode":"live"}}"#);
        for bad in ["", "a b", "--loud", "a/b", "a\"b"] {
            assert_eq!(placed(Some(bad)), None, "{bad}");
        }
        let resting = one.resting(&BTreeMap::new());
        assert!(resting.iter().all(|(_, text)| !text.contains("$voice")));
        for wrong in [json!("speak as $voice"), json!(["$voice"]), json!({"$voice": 1})] {
            let mut one = one.clone();
            let file = one.files.get_mut(".example/settings.json").unwrap();
            file.insert("other".into(), wrong.clone());
            assert_eq!(one.problems().len(), 1, "{wrong}");
        }
    }

    #[test]
    fn the_helper_gets_only_what_it_needs() {
        let described: Value = serde_json::from_str(&terminal().description("1.2.3", Some(false))).unwrap();
        assert_eq!(described["version"], "1.2.3");
        assert_eq!(described["keys"]["start"], "/talk\r");
        assert_eq!(described["answer"], false);
        assert_eq!(described.get("files"), None);
    }
}
