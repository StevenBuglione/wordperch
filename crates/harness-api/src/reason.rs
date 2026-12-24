pub const UNKNOWN: &str = "other";

const SKIPPED: usize = 4;

const OPEN: &str = "open";
const ANOTHER_TOOL: &str = "another_tool";
const ONLY_ANOTHER_TOOL: &str = "only_another_tool";

pub const SETTINGS: [&str; 10] = [
    "claude_code_version",
    "tools",
    "mcp_servers",
    "slash_commands",
    "skills",
    "apiKeySource",
    "permissionMode",
    "cwd",
    "additional_directories",
    "plugins",
];

const PROGRAM_TOOLS: [&str; 36] = [
    "ask_custom_permission",
    "ask_permission",
    "ask_question",
    "browser_subagent",
    "call_mcp_tool",
    "command_status",
    "define_subagent",
    "delete_file",
    "edit_file",
    "execute_browser_javascript",
    "find_by_name",
    "generate_image",
    "grep_search",
    "invoke_subagent",
    "list_dir",
    "list_permissions",
    "list_resources",
    "manage_inbox",
    "manage_subagents",
    "manage_task",
    "multi_replace_file_content",
    "open_browser_url",
    "read_browser_page",
    "read_file",
    "read_resource",
    "read_url_content",
    "replace_file_content",
    "run_command",
    "schedule",
    "search_web",
    "send_command_input",
    "send_message",
    "update_steps",
    "view_file",
    "write_file",
    "write_to_file",
];

pub const REASONS: [(&str, &str); 114] = [
    ("started with more than WordPerch allows", OPEN),
    ("sent something WordPerch doesn't know", "unknown_form"),
    ("sent something before it said how it started", "too_early"),
    ("tried something WordPerch doesn't allow", "denied"),
    ("sent an answer WordPerch can't read", "unreadable"),
    ("answered with another model", "another_model"),
    ("is signed out", "signed_out"),
    ("can't use this account", "account_refused"),
    ("reached your plan's limit", "plan_limit"),
    ("is overloaded", "overloaded"),
    ("refused the request", "request_refused"),
    ("did not finish its answer", "unfinished"),
    ("did not say which account is signed in", "account_unsaid"),
    ("did not say whether an account is signed in", "account_unsaid"),
    ("was stopped", "stopped"),
    ("stopped", "stopped"),
    ("used something other than a reply", "not_a_reply"),
    ("used something other than WordPerch's tools", "not_a_tool_of_ours"),
    ("used a tool that isn't WordPerch's", ANOTHER_TOOL),
    ("only tried a tool that isn't WordPerch's", ONLY_ANOTHER_TOOL),
    ("printed a line that is not an event", "not_an_event"),
    ("printed an unexpected event", "unexpected_event"),
    ("sent an item without a body", "empty_item"),
    ("reported the sign-in was refused", "sign_in_refused"),
    ("reported a plan limit", "plan_limit"),
    ("reported a failure", "reported_failure"),
    ("has no sign-in", "signed_out"),
    ("isn't signed in with ChatGPT", "another_sign_in"),
    ("opened no conversation", "no_conversation"),
    ("returned an unexpected voice session", "unexpected_session"),
    ("has no account check", "unsupported"),
    ("has no live voice", "unsupported"),
    ("only answers tasks and lists models", "unsupported"),
    ("only answers tasks", "unsupported"),
    ("only holds live conversations", "unsupported"),
    ("closed during the conversation", "connection_closed"),
    ("closed the connection", "connection_closed"),
    ("closed the voice", "connection_closed"),
    ("needs you to sign in again", "signed_out"),
    ("ended its voice", "voice_ended"),
    (
        "is another version than the one WordPerch knows, so its voice stays off",
        "another_version",
    ),
    (
        "asked for a permission, which WordPerch never gives during a conversation",
        "asked_permission",
    ),
    (
        "showed a screen WordPerch doesn't know, so its voice was stopped",
        "unknown_screen",
    ),
    (
        "asked its first question differently than WordPerch knows, so its voice was stopped",
        "unknown_question",
    ),
    ("never said it was ready", "never_ready"),
    ("did not start its voice in time", "voice_too_slow"),
    ("did not open the microphone", "no_microphone"),
    ("does not offer live voice to this account", "voice_not_offered"),
    ("has a question for you to answer in WordPerch first", "question_waits"),
    ("has a question that waits for an answer", "question_waits"),
    ("could not carry on the conversation", "reported_failure"),
    ("refused the key", "key_refused"),
    ("has no credit left", "no_credit"),
    ("is at its limit for now", "rate_limited"),
    ("doesn't have that model", "model_missing"),
    ("ended the session", "session_ended"),
    ("refused WordPerch's session settings", "settings_refused"),
    ("reported a problem", "reported_failure"),
    ("ended during ", "ended_early"),
    ("refused ", "step_refused"),
    ("switched models", "another_model"),
    ("switched modes", "another_mode"),
    ("didn't end its answer normally", "unfinished"),
    ("has no model setting", "no_model_setting"),
    ("isn't on the one model WordPerch chose", "another_model"),
    ("no longer offers the chosen model", "model_missing"),
    ("didn't change to the chosen model", "another_model"),
    ("opened no session", "no_conversation"),
    ("isn't in a mode that asks before it acts", "another_mode"),
    ("asked for a tool or a file", "asked_for_a_tool"),
    ("wrote too much", "too_much"),
    ("did not answer in time", "too_slow"),
    ("did not start the conversation in time", "too_slow"),
    ("answered without the whole conversation", "partly_read"),
    ("showed a saved sign-in", "showed_a_secret"),
    ("ended without an answer", "ended_early"),
    ("ended before the conversation", "ended_early"),
    ("was sent a message its plugin doesn't list", "unlisted_message"),
    ("has no command for this", "unsupported"),
    ("sent a message that isn't text", "unreadable"),
    ("The harness plugin stopped working", "plugin_stopped"),
    ("The harness plugin took too long", "plugin_too_slow"),
    ("The harness plugin or its program sent too much at once", "too_much"),
    ("The session has ended", "ended_early"),
    ("The harness plugin can't be loaded", "plugin_missing"),
    ("can't be started this way", "not_started"),
    ("can't be started with this choice", "not_started"),
    ("can't be started for this task", "not_started"),
    ("did not start", "not_started"),
    ("the answer has another shape", "another_shape"),
    ("the answer was not grounded in the passage", "ungrounded"),
    ("the step ended", "ended_early"),
    ("OpenRouter is rate limiting the model", "rate_limited"),
    ("is busy with something else", "busy"),
    ("is in a live conversation", "busy"),
    ("is no longer approved", "not_approved"),
    ("was turned off during the conversation", "turned_off"),
    ("The service refused the key.", "key_refused"),
    ("The service took too long.", "too_slow"),
    ("The service couldn't be reached.", "unreachable"),
    ("The connection to the service ended early.", "connection_closed"),
    ("The service sent back its key.", "showed_a_secret"),
    ("The service's certificate isn't trusted.", "certificate_refused"),
    ("voice connection failed", "connection_failed"),
    ("voice connection timed out", "connection_failed"),
    ("voice connection dropped", "connection_closed"),
    ("voice connection closed", "connection_closed"),
    (
        "The image was built from a recipe this server no longer trusts",
        "image_untrusted",
    ),
    ("The image is no longer on this server", "image_missing"),
    ("There is no image of ", "image_missing"),
    ("The image on the engine is not the one recorded", "image_changed"),
    ("The image's labels don't match what it was built from", "image_changed"),
    ("The image is not labelled as ", "image_changed"),
    ("The image of ", "image_unrecorded"),
];

pub fn of_the_image(reason: &str) -> bool {
    reason.starts_with("image_")
}

fn named(sentence: &str) -> Option<&'static str> {
    let plain = sentence.split(": ").next().unwrap_or(sentence);
    let plain = plain.split(" (").next().unwrap_or(plain);
    let whole = REASONS.iter().find(|(words, _)| *words == plain);
    let begun = || {
        let mut open = REASONS.iter().filter(|(words, _)| words.ends_with(' '));
        open.find(|(words, _)| plain.starts_with(words))
    };
    whole.or_else(begun).map(|(_, name)| *name)
}

pub fn reason(detail: &str) -> &'static str {
    let later = detail
        .match_indices(' ')
        .take(SKIPPED)
        .filter_map(|(at, _)| detail.get(at + 1..));
    std::iter::once(detail).chain(later).find_map(named).unwrap_or(UNKNOWN)
}

pub fn setting(detail: &str) -> Option<&'static str> {
    let (_, told) = detail.split_once(": ")?;
    let known: &[&'static str] = match reason(detail) {
        OPEN => &SETTINGS,
        ANOTHER_TOOL | ONLY_ANOTHER_TOOL => &PROGRAM_TOOLS,
        _ => return None,
    };
    let known = known.iter().copied().find(|name| *name == told);
    Some(known.unwrap_or(UNKNOWN))
}

pub fn program_tool(name: &str) -> &'static str {
    let known = PROGRAM_TOOLS.iter().copied().find(|known| *known == name);
    known.unwrap_or(UNKNOWN)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    #[test]
    fn a_sentence_becomes_its_name_and_anything_else_is_other() {
        for (detail, name) in [
            ("used something other than a reply", "not_a_reply"),
            ("Codex used something other than a reply", "not_a_reply"),
            ("sent something WordPerch doesn't know: user/text", "unknown_form"),
            ("ended during session/prompt", "ended_early"),
            ("OpenCode refused session/new", "step_refused"),
            ("refused the key", "key_refused"),
            ("Elinor walked to the harbour", UNKNOWN),
            ("used something other than a reply and said Elinor", UNKNOWN),
            ("", UNKNOWN),
        ] {
            assert_eq!(reason(detail), name, "{detail}");
        }
    }

    #[test]
    fn every_way_an_image_is_refused_has_a_name() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = std::fs::read_to_string(root.join("crates/agents/src/images.rs")).unwrap();
        let (_, verify) = source.split_once("async fn verify(").unwrap();
        let (verify, _) = verify.split_once("async fn prune(").unwrap();
        let said: Vec<&str> = verify
            .split('"')
            .filter(|words| words.starts_with("The image"))
            .collect();
        assert!(said.len() > 4, "{said:?}");
        for words in said {
            assert!(of_the_image(reason(words)), "{words}");
        }
        assert_eq!(reason("There is no image of claude yet"), "image_missing");
        assert_eq!(
            reason("The image of claude has no build record. Update it from Admin"),
            "image_unrecorded"
        );
        assert!(!of_the_image(reason("refused the key")));
    }

    #[test]
    fn a_setting_is_named_only_from_the_list() {
        let open = "started with more than WordPerch allows";
        for (detail, name) in [
            (format!("{open}: skills"), Some("skills")),
            (format!("Claude {open}: apiKeySource"), Some("apiKeySource")),
            (format!("{open}: Elinor"), Some(UNKNOWN)),
            (format!("{open}: skills: Elinor"), Some(UNKNOWN)),
            (open.to_owned(), None),
            ("used something other than a reply: skills".to_owned(), None),
            ("Elinor walked: skills".to_owned(), None),
        ] {
            assert_eq!(setting(&detail), name, "{detail}");
        }
    }

    #[test]
    fn a_programs_own_tool_is_named_only_from_the_list() {
        let used = "used a tool that isn't WordPerch's";
        for (detail, name) in [
            (format!("{used}: run_command"), Some("run_command")),
            (format!("Antigravity {used}: call_mcp_tool"), Some("call_mcp_tool")),
            (
                "only tried a tool that isn't WordPerch's: write_file".to_owned(),
                Some("write_file"),
            ),
            (format!("{used}: rm Elinor"), Some(UNKNOWN)),
            (used.to_owned(), None),
        ] {
            assert_eq!(setting(&detail), name, "{detail}");
        }
        assert_eq!(reason(&format!("{used}: run_command")), ANOTHER_TOOL);
    }

    #[test]
    fn every_tool_antigravitys_plugin_names_is_listed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = std::fs::read_to_string(root.join("plugins/harnesses/antigravity/src/lib.rs")).unwrap();
        let (_, tools) = source.split_once("const OWN_TOOLS").unwrap();
        let (_, tools) = tools.split_once("= [").unwrap();
        let (tools, _) = tools.split_once("];").unwrap();
        let named: Vec<&str> = tools.split('"').skip(1).step_by(2).collect();
        assert_eq!(named, PROGRAM_TOOLS);
    }

    #[test]
    fn every_setting_claude_is_checked_for_is_listed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = std::fs::read_to_string(root.join("plugins/harnesses/claude/src/events.rs")).unwrap();
        let (_, checks) = source.split_once("let checks = [").unwrap();
        let (checks, _) = checks.split_once("];").unwrap();
        let mut checked: Vec<&str> = checks
            .split('(')
            .filter_map(|check| check.trim_start().strip_prefix('"')?.split_once("\","))
            .map(|(name, _)| name)
            .collect();
        checked.dedup();
        assert_eq!(checked, SETTINGS);
    }

    #[test]
    fn a_name_is_a_plain_word_and_a_sentence_is_listed_once() {
        for (at, (sentence, name)) in REASONS.iter().enumerate() {
            assert!(name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{name}");
            let later = REASONS.iter().skip(at + 1);
            assert!(later.clone().all(|(other, _)| other != sentence), "{sentence}");
        }
    }

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() && name != "target" {
                sources(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "rs") && !name.contains("test") {
                found.push(path);
            }
        }
    }

    fn sentence(after: &str) -> Option<String> {
        let end = after.find(|c: char| !c.is_ascii_alphanumeric())?;
        let mut rest = after.get(end..)?.trim_start();
        for opening in [",", ".because(", "std::borrow::", "Cow::Borrowed(", "format!("] {
            rest = rest.strip_prefix(opening).unwrap_or(rest).trim_start();
        }
        let (words, _) = rest.strip_prefix('"')?.split_once('"')?;
        Some(words.replace("{}", "x"))
    }

    #[test]
    fn every_sentence_a_shipped_adapter_or_the_runner_gives_has_a_name() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        for folder in [
            "plugins/harnesses",
            "plugins/voice-agents",
            "plugins/sdk/harness/src",
            "crates/intelligence/src/harness",
        ] {
            sources(&root.join(folder), &mut files);
        }
        files.push(root.join("crates/intelligence/src/harness.rs"));
        let mut told = 0;
        let mut unnamed = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let said: Vec<String> = text.split("Problem::").skip(1).filter_map(sentence).collect();
            told += said.len();
            let strange = said.into_iter().filter(|words| reason(words) == UNKNOWN);
            unnamed.extend(strange.map(|words| format!("{}: {words}", file.display())));
        }
        assert!(unnamed.is_empty(), "give these a name in REASONS: {unnamed:#?}");
        assert!(told > 60, "only {told} sentences were found");
    }
}
