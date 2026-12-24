use serde_json::{Map, Value, json};

use super::code;

fn muted(fault: &Value) -> Map<String, Value> {
    [("type".to_owned(), json!("mute")), ("fault".to_owned(), fault.clone())]
        .into_iter()
        .collect()
}

#[test]
fn a_phone_can_say_which_step_failed() {
    for fault in ["start:-10875", "silent", "input:none", "session:560557684"] {
        assert_eq!(code(&muted(&json!(fault)), "fault").as_deref(), Some(fault));
    }
}

#[test]
fn nothing_but_a_short_code_reaches_the_log() {
    for fault in [
        json!(null),
        json!(""),
        json!("Call me Ishmael"),
        json!("a".repeat(41)),
        json!("a\nb"),
    ] {
        assert_eq!(code(&muted(&fault), "fault"), None, "{fault}");
    }
    assert_eq!(code(&Map::new(), "why"), None);
}
