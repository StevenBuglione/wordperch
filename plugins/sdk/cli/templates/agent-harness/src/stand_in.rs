use serde_json::{Value, json};
use wordperch_harness::contract::{Said, StandIn};

pub(crate) struct Program;

impl StandIn for Program {
    fn start(arguments: &[String]) -> (Self, Said) {
        assert_eq!(arguments, ["answer"]);
        (Self, Said::default())
    }

    fn read(&mut self, line: &str) -> Said {
        let asked: Value = serde_json::from_str(line).unwrap_or_default();
        if asked.get("kind").and_then(Value::as_str) != Some("ask") {
            return Said::default().line(json!({"kind": "error", "reason": "unknown request"}).to_string());
        }
        Said::default()
            .line(json!({"kind": "piece", "text": "The key is "}).to_string())
            .line(json!({"kind": "piece", "text": "beside the river. [1]"}).to_string())
            .line(json!({"kind": "done"}).to_string())
    }
}
