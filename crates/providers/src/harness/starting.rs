use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::Instant;
use wordperch_harness_api::{Terminal, program_tool};

const GUARD: &str = "wordperch-allow ";
const CALLS: &str = "/tool_calls";
const PROGRAM_LOG: &str = ".gemini/antigravity-cli/cli.log";
const LOADED: &str = "loaded 1 named hooks from 1 hooks.json file(s)";
const TOLD_FOLDER: &str = "/.gemini/antigravity/";
const REAL_FOLDER: &str = "/.gemini/antigravity-cli/";
const UNGUARDED: &str = "not_guarded";
const ASKS: &str = "asks_permission";
const PASSING: [&str; 1] = ["authenticating"];
const LASTS: Duration = Duration::from_secs(15);
const SETTLES: Duration = Duration::from_secs(3);
const SETTLES_AGAIN: Duration = Duration::from_secs(7);
const TOO_EARLY: &str = "live_mode_unavailable";
const PRESS: &str = r#"{"do":"press""#;
const START: &str = "start";
const STOP: &str = "stop";
const ESCAPE: &str = "\u{1b}";
const CONFIRMS: [char; 2] = ['\r', '\n'];
const NEVER_READY: [&str; 4] = ["unknown_page", "no_status", "not_started", "not_listening"];
const CHANGED: &str = "changed_page";
const MOST_LOOKS: usize = 12;
const LONGEST_NAME: usize = 32;
const MOST_STEPS: usize = 60;
const REFUSED: &str = "refused";
const READER_SOUND: &str = "first sound from the reader";
const PROGRAM_SOUND: &str = "first sound from the program";
const WORDS: &str = "first words written";
const MODEL: &str = "model";
const LONGEST_MODEL: usize = 60;

const SENTENCES: [(&str, &str); 7] = [
    ("Voice is not available for this account or plan.", "account_or_plan"),
    ("Voice is not available in your location.", "location"),
    ("Live mode isn't available in this session.", TOO_EARLY),
    (
        "Live mode needs the CLI's in-process language server.",
        "no_language_server",
    ),
    ("Couldn't open the microphone", "microphone"),
    ("Couldn't open the speaker", "speaker"),
    (
        "Couldn't start a conversation for live mode",
        "conversation_not_started",
    ),
];

fn unframed(button: &str) -> &str {
    let inside = button.strip_prefix('[').and_then(|rest| rest.strip_suffix(']'));
    inside.map(str::trim).filter(|word| !word.is_empty()).unwrap_or(button)
}

fn keys_that_approve_nothing(terminal: &mut Terminal) {
    terminal
        .keys
        .retain(|name, typed| name == START || !typed.contains(CONFIRMS));
    terminal.keys.insert(STOP.to_owned(), ESCAPE.to_owned());
}

fn as_the_helper_reads(terminal: &Terminal) -> Terminal {
    let mut terminal = terminal.clone();
    keys_that_approve_nothing(&mut terminal);
    for checkbox in terminal.pages.iter_mut().filter_map(|page| page.checkbox.as_mut()) {
        for button in std::iter::once(&mut checkbox.button).chain(&mut checkbox.others) {
            *button = unframed(button).to_owned();
        }
    }
    let refused = &mut terminal.phrases.refused;
    for (sentence, _) in SENTENCES {
        if !refused.iter().any(|known| known == sentence) {
            refused.push(sentence.to_owned());
        }
    }
    terminal
}

fn guards(terminal: &Terminal) -> Vec<String> {
    let texts = terminal.files.values().flat_map(serde_json::Map::values);
    let texts: Vec<String> = texts.map(ToString::to_string).collect();
    let command = texts.iter().find_map(|text| text.split_once(GUARD));
    let named = command.and_then(|(_, rest)| rest.split('"').next()).unwrap_or_default();
    named.split_whitespace().skip(1).map(str::to_owned).collect()
}

pub fn described(terminal: &Terminal, version: &str, answer: Option<bool>) -> String {
    let told = as_the_helper_reads(terminal).description(version, answer);
    let Ok(Value::Object(mut fields)) = serde_json::from_str(&told) else {
        return told;
    };
    fields.insert(
        "transcripts".to_owned(),
        json!({"told": TOLD_FOLDER, "written": REAL_FOLDER}),
    );
    if !guards(terminal).is_empty() {
        fields.insert(
            "guard".to_owned(),
            json!({"calls": CALLS, "log": PROGRAM_LOG, "loaded": LOADED}),
        );
    }
    Value::Object(fields).to_string()
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Event {
    #[serde(rename = "event")]
    kind: String,
    state: String,
    why: String,
    line: String,
    tool: String,
    on: bool,
}

#[derive(Debug)]
pub struct Settling {
    pause: Duration,
    too_early: AtomicBool,
}

impl Settling {
    fn waits(pause: Duration) -> Arc<Self> {
        Arc::new(Self {
            pause,
            too_early: AtomicBool::new(false),
        })
    }

    pub fn first() -> Arc<Self> {
        Self::waits(SETTLES)
    }

    pub fn again() -> Arc<Self> {
        Self::waits(SETTLES_AGAIN)
    }

    pub fn was_too_early(&self) -> bool {
        self.too_early.load(Ordering::Acquire)
    }
}

#[derive(Debug)]
struct Held {
    line: String,
    until: Instant,
}

#[derive(Debug)]
pub(super) struct Watch {
    program: String,
    began: Instant,
    microphones: Vec<String>,
    tools: Vec<String>,
    settling: Arc<Settling>,
    held: Option<Held>,
    talking: bool,
    told_once: Vec<&'static str>,
    steps: usize,
}

fn plain(name: &str) -> &str {
    let fits = (1..=LONGEST_NAME).contains(&name.len());
    let letters = name
        .bytes()
        .all(|b| b.is_ascii_alphabetic() || matches!(b, b'_' | b'-'));
    if fits && letters { name } else { "unnamed" }
}

fn names(words: &str) -> String {
    let words = words.split([' ', ':']).filter(|word| !word.is_empty());
    words.take(MOST_LOOKS).map(plain).collect::<Vec<_>>().join(" ")
}

fn refusal(sentence: &str) -> &'static str {
    let known = SENTENCES.iter().find(|(known, _)| *known == sentence);
    known.map_or("other_words", |(_, name)| name)
}

impl Watch {
    pub(super) fn new(program: &str, terminal: &Terminal) -> Self {
        Self {
            program: program.to_owned(),
            began: Instant::now(),
            microphones: terminal.record.clone(),
            tools: guards(terminal),
            settling: Settling::first(),
            held: None,
            talking: false,
            told_once: Vec::new(),
            steps: 0,
        }
    }

    pub(super) fn settles(&mut self, settling: &Arc<Settling>) {
        self.settling = Arc::clone(settling);
    }

    pub(super) fn limit(&self) -> Option<Instant> {
        self.held.as_ref().filter(|_| !self.talking).map(|held| held.until)
    }

    pub(super) fn lasted(&mut self) -> Option<String> {
        self.held.take().map(|held| held.line)
    }

    pub(super) fn sees(&mut self, line: String) -> Option<String> {
        if line.starts_with(r#"{"event":"sound""#) {
            return Some(line);
        }
        let Ok(event) = serde_json::from_str::<Event>(&line) else {
            return Some(line);
        };
        if let Some(step) = self.step(&event) {
            self.note(&step);
        }
        match event.kind.as_str() {
            "state" if PASSING.contains(&event.state.as_str()) => {
                let until = Instant::now() + LASTS;
                self.held.get_or_insert(Held { line, until });
                return None;
            }
            "state" => self.held = None,
            "page" | "answered" => {
                if let Some(held) = &mut self.held {
                    held.until = Instant::now() + LASTS;
                }
            }
            "looked" | "guarded" | "allowed" | "declined" => return None,
            "failed" if event.why == UNGUARDED => return Some(line.replacen(UNGUARDED, ASKS, 1)),
            "voice" if event.on => self.talking = true,
            "voice" => return self.lasted().or(Some(line)),
            "failed" if event.why == REFUSED && refusal(&event.line) == TOO_EARLY => {
                self.settling.too_early.store(true, Ordering::Release);
            }
            "failed" if NEVER_READY.contains(&event.why.as_str()) => return self.lasted().or(Some(line)),
            _ => {}
        }
        Some(line)
    }

    pub(super) fn pause_before(&self, text: &str) -> Option<Duration> {
        text.starts_with(PRESS).then_some(self.settling.pause)
    }

    pub(super) fn wrote(&mut self, text: &str) {
        if text.starts_with(PRESS) {
            self.note("key pressed");
        } else if text.starts_with(r#"{"do":"sound""#)
            && let Some(step) = self.once(READER_SOUND)
        {
            self.note(&step);
        }
    }

    fn once(&mut self, step: &'static str) -> Option<String> {
        let first = !self.told_once.contains(&step);
        first.then(|| {
            self.told_once.push(step);
            step.to_owned()
        })
    }

    fn model(&mut self, line: &str) -> Option<String> {
        if self.told_once.contains(&MODEL) {
            return None;
        }
        let step: Value = serde_json::from_str(line).ok()?;
        let model = step.get("model")?.as_str().filter(|name| {
            let known = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
            (1..=LONGEST_MODEL).contains(&name.len()) && name.bytes().all(known)
        })?;
        self.once(MODEL).map(|step| format!("{step} {model}"))
    }

    fn tool<'a>(&'a self, name: &'a str) -> &'a str {
        if self.tools.iter().any(|known| known == name) {
            name
        } else {
            program_tool(name)
        }
    }

    fn step(&mut self, event: &Event) -> Option<String> {
        let state = event.state.as_str();
        let answered = self.told_once.contains(&PROGRAM_SOUND);
        Some(match event.kind.as_str() {
            "state" if !answered || PASSING.contains(&state) => format!("state {}", plain(state)),
            "page" => format!("page {}", plain(&event.line)),
            "answered" => "question answered".to_owned(),
            "voice" if event.on => "voice on".to_owned(),
            "voice" => "voice off".to_owned(),
            "tool" if self.microphones.contains(&event.tool) => "microphone opened".to_owned(),
            "tool" if !answered => "speaker opened".to_owned(),
            "refused" => format!("tool {} refused", plain(&event.tool)),
            "speaking" if event.on => return self.once(PROGRAM_SOUND),
            "transcript" => return self.once(WORDS).or_else(|| self.model(&event.line)),
            "failed" if event.why == REFUSED => format!("failed refused {}", refusal(&event.line)),
            "failed" if event.why == CHANGED => format!("failed {CHANGED} {}", names(&event.line)),
            "guarded" => "tools are guarded".to_owned(),
            "allowed" | "declined" => format!("{} {}", event.kind, self.tool(&event.tool)),
            "failed" if [UNGUARDED, ASKS].contains(&event.why.as_str()) && !event.line.is_empty() => {
                format!("failed {} {}", plain(&event.why), self.tool(&event.line))
            }
            "looked" => format!("after {}", names(&event.line)),
            "failed" => format!("failed {}", plain(&event.why)),
            _ => return None,
        })
    }

    fn note(&mut self, step: &str) {
        self.steps += 1;
        if self.steps > MOST_STEPS {
            return;
        }
        let seconds = format!("{:.1}", self.began.elapsed().as_secs_f64());
        tracing::info!(program = self.program, step, seconds, "a step of a terminal's voice");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terminal() -> Terminal {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest =
            std::fs::read_to_string(root.join("plugins/contract-fixtures/wordperch-antigravity.json")).unwrap();
        let manifest: Value = serde_json::from_str(&manifest).unwrap();
        let terminal = manifest.pointer("/harness/terminal").unwrap();
        serde_json::from_value(terminal.clone()).unwrap()
    }

    fn watch() -> Watch {
        Watch::new("test", &terminal())
    }

    fn state(name: &str) -> String {
        json!({"event": "state", "state": name, "on": false}).to_string()
    }

    fn failed(why: &str) -> String {
        json!({"event": "failed", "why": why, "on": false}).to_string()
    }

    fn voice(on: bool) -> String {
        json!({"event": "voice", "on": on}).to_string()
    }

    #[tokio::test]
    async fn reading_a_saved_sign_in_is_kept_back_until_the_next_state() {
        let mut watch = watch();
        assert_eq!(watch.sees(state("initializing")), Some(state("initializing")));
        assert_eq!(watch.sees(state("authenticating")), None);
        assert!(watch.limit().is_some());
        assert_eq!(watch.sees(state("idle")), Some(state("idle")));
        assert_eq!((watch.limit(), watch.lasted()), (None, None));
    }

    #[tokio::test]
    async fn a_sign_in_that_lasts_is_passed_on_and_repeats_do_not_put_it_off() {
        let mut watch = watch();
        assert_eq!(watch.sees(state("authenticating")), None);
        let limit = watch.limit().unwrap();
        assert!(limit <= Instant::now() + LASTS && limit > Instant::now() + LASTS / 2);
        assert_eq!(watch.sees(state("authenticating")), None);
        assert_eq!(watch.limit(), Some(limit));
        assert_eq!(watch.lasted(), Some(state("authenticating")));
    }

    #[tokio::test]
    async fn a_start_that_ends_while_signing_in_is_told_as_the_sign_in() {
        for why in NEVER_READY {
            let mut watch = watch();
            assert_eq!(watch.sees(state("authenticating")), None);
            assert_eq!(watch.sees(failed(why)), Some(state("authenticating")), "{why}");
        }
        for why in ["another_version", "asks_permission", "refused", "changed_page"] {
            let mut watch = watch();
            assert_eq!(watch.sees(state("authenticating")), None);
            assert_eq!(watch.sees(failed(why)), Some(failed(why)), "{why}");
        }
    }

    #[tokio::test]
    async fn signing_in_again_during_a_talk_ends_it_only_when_voice_ends() {
        let mut watch = watch();
        for line in [state("idle"), voice(true)] {
            assert_eq!(watch.sees(line.clone()), Some(line));
        }
        assert_eq!(watch.sees(state("authenticating")), None);
        assert_eq!(watch.limit(), None);
        let answer = json!({"event": "speaking", "on": true}).to_string();
        assert_eq!(watch.sees(answer.clone()), Some(answer));
        assert_eq!(watch.sees(voice(false)), Some(state("authenticating")));
    }

    #[tokio::test]
    async fn steps_hold_names_and_never_what_the_program_wrote() {
        let mut watch = watch();
        let mut steps = Vec::new();
        for event in [
            json!({"event": "state", "state": "reader@example.com", "version": "1"}),
            json!({"event": "state", "state": "idle"}),
            json!({"event": "page", "line": "colors"}),
            json!({"event": "voice", "on": true}),
            json!({"event": "tool", "tool": "parec", "arguments": ["Ada"]}),
            json!({"event": "tool", "tool": "paplay"}),
            json!({"event": "refused", "tool": "sh", "why": "Ada"}),
            json!({"event": "transcript", "line": "Ada"}),
            json!({"event": "transcript", "line": r#"{"model": "reader@example.com", "content": "Ada"}"#}),
            json!({"event": "transcript", "line": r#"{"model": "sample-4.1-low", "content": "Ada"}"#}),
            json!({"event": "transcript", "line": r#"{"model": "sample-4.1-high", "content": "Ada"}"#}),
            json!({"event": "speaking", "on": true}),
            json!({"event": "state", "state": "tool_use"}),
            json!({"event": "failed", "why": "refused", "line": "Voice is not available in your location."}),
            json!({"event": "failed", "why": "refused", "line": "Ada"}),
            json!({"event": "looked", "line": "down: box-changed other-gone reader@example.com"}),
            json!({"event": "failed", "why": "changed_page", "line": "terms: focus"}),
            json!({"event": "guarded"}),
            json!({"event": "allowed", "tool": "mcp_wordperch_read_passage"}),
            json!({"event": "declined", "tool": "run_command"}),
            json!({"event": "declined", "tool": "reader@example.com"}),
            json!({"event": "failed", "why": "not_guarded", "line": "search_web"}),
            json!({"event": "failed", "why": "asks_permission", "line": "Ada"}),
        ] {
            steps.extend(watch.step(&serde_json::from_value(event).unwrap()));
        }
        assert_eq!(
            steps,
            [
                "state unnamed",
                "state idle",
                "page colors",
                "voice on",
                "microphone opened",
                "speaker opened",
                "tool sh refused",
                "first words written",
                "model sample-4.1-low",
                "first sound from the program",
                "failed refused location",
                "failed refused other_words",
                "after down box-changed other-gone unnamed",
                "failed changed_page terms focus",
                "tools are guarded",
                "allowed mcp_wordperch_read_passage",
                "declined run_command",
                "declined other",
                "failed not_guarded search_web",
                "failed asks_permission other",
            ]
        );
    }

    #[tokio::test]
    async fn how_a_page_looked_is_for_the_log_alone() {
        let looked = json!({"event": "looked", "line": "down: button-gone"}).to_string();
        assert_eq!(watch().sees(looked), None);
    }

    #[tokio::test]
    async fn a_refused_tool_goes_unmentioned_and_an_unguarded_one_ends_the_talk() {
        let mut watch = watch();
        for kind in ["guarded", "allowed", "declined"] {
            assert_eq!(
                watch.sees(json!({"event": kind, "tool": "run_command"}).to_string()),
                None
            );
        }
        assert_eq!(watch.sees(failed(UNGUARDED)), Some(failed(ASKS)));
    }

    #[test]
    fn the_helper_learns_whether_the_plugin_guards_its_tools() {
        let told = |terminal: &Terminal| -> Value {
            serde_json::from_str(&described(terminal, "1.5.29", Some(false))).unwrap()
        };
        let mut terminal = terminal();
        assert_eq!(
            told(&terminal).get("guard"),
            Some(&json!({"calls": CALLS, "log": PROGRAM_LOG, "loaded": LOADED}))
        );
        assert_eq!(guards(&terminal).len(), 29);
        assert_eq!(
            told(&terminal).pointer("/transcripts"),
            Some(&json!({"told": TOLD_FOLDER, "written": REAL_FOLDER}))
        );
        terminal.files.remove(".gemini/config/hooks.json");
        assert_eq!(told(&terminal).get("guard"), None);
    }

    #[test]
    fn a_button_is_looked_for_by_its_word_because_the_focus_takes_its_brackets() {
        let pages = as_the_helper_reads(&terminal()).pages;
        let [checkbox] = pages
            .iter()
            .filter_map(|page| page.checkbox.as_ref())
            .collect::<Vec<_>>()[..]
        else {
            panic!("{pages:?}")
        };
        assert_eq!(
            (checkbox.button.as_str(), checkbox.others.as_slice()),
            ("Done", &["Previous".to_owned()][..])
        );
        for (button, word) in [("[ OK ]", "OK"), ("Send", "Send"), ("[]", "[]"), ("[Open", "[Open")] {
            assert_eq!(unframed(button), word);
        }
    }

    #[test]
    fn no_key_after_the_start_can_confirm_what_the_program_asks() {
        let mut terminal = terminal();
        assert_eq!(terminal.keys.get(STOP).map(String::as_str), Some("/voice stop\r"));
        terminal.keys.insert("talkOver".into(), "/voice duplex on\r".into());
        terminal.keys.insert("quiet".into(), "m".into());
        let keys = as_the_helper_reads(&terminal).keys;
        let told: Vec<_> = keys
            .iter()
            .map(|(name, typed)| (name.as_str(), typed.as_str()))
            .collect();
        assert_eq!(told, [("quiet", "m"), ("start", "/voice live\r"), ("stop", "\u{1b}")]);
    }

    #[test]
    fn only_a_key_waits_for_the_program_to_settle() {
        let press = json!({"do": "press", "key": "start"}).to_string();
        let mut watch = watch();
        assert_eq!(watch.pause_before(&press), Some(SETTLES));
        for order in [json!({"do": "sound", "pcm": ""}), json!({"do": "hush"})] {
            assert_eq!(watch.pause_before(&order.to_string()), None);
        }
        watch.settles(&Settling::again());
        assert_eq!(watch.pause_before(&press), Some(SETTLES_AGAIN));
    }

    #[test]
    fn the_longer_pause_ends_before_the_helper_gives_up_on_a_still_screen() {
        let patience = Duration::from_secs(terminal().patience_seconds.into());
        assert!(SETTLES_AGAIN + Duration::from_secs(2) < patience, "{patience:?}");
    }

    #[tokio::test]
    async fn only_live_mode_that_is_not_there_yet_was_too_early() {
        for (sentence, name) in SENTENCES {
            let (mut watch, settling) = (watch(), Settling::first());
            watch.settles(&settling);
            let refused = json!({"event": "failed", "why": "refused", "line": sentence}).to_string();
            assert_eq!(watch.sees(refused.clone()), Some(refused));
            assert_eq!(settling.was_too_early(), name == TOO_EARLY, "{name}");
        }
    }

    #[test]
    fn known_refusals_join_the_plugins_own_once() {
        let phrases = as_the_helper_reads(&terminal()).phrases.refused;
        assert_eq!(phrases.len(), SENTENCES.len());
        assert!(
            SENTENCES
                .iter()
                .all(|(known, _)| phrases.iter().any(|one| one == known))
        );
    }
}
