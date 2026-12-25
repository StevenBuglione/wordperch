use serde_json::{Value, json};
use wordperch_plugins::qualification::replay;

fn candidate() -> Vec<u8> {
    include_bytes!("../../../plugins/shelf/wordperch-codex.wasm").to_vec()
}

fn start() -> Value {
    json!({"scenarios":[{
        "name":"start",
        "operation":"conversation",
        "initial":[{"write":"initialize"}],
        "steps":[{"send":{"line":"{\"id\":1,\"result\":{}}"},"expect":[{"write":"initialized"},{"write":"account/read"}]}]
    }]})
}

#[tokio::test]
async fn a_replayed_transcript_fails_on_changed_protocol_or_unexpected_tools() {
    let mut suite = start();
    let result = replay(candidate(), suite.to_string().as_bytes()).await;
    assert_eq!(result, Ok(()));
    suite["scenarios"][0]["steps"][0]["expect"][1]["write"] = json!("unsafe_tool");
    assert!(replay(candidate(), suite.to_string().as_bytes()).await.is_err());
}

#[tokio::test]
async fn a_program_author_can_never_supply_commands_or_skip_observations() {
    let mut suite = start();
    suite["scenarios"][0]["command"] = json!("forbidden");
    for invalid in [
        suite,
        json!({"scenarios":[]}),
        json!({"scenarios":[{
            "name":"empty","operation":"models","initial":[],"steps":[{"send":"stop","expect":[]}]
        }]}),
    ] {
        assert!(replay(Vec::new(), invalid.to_string().as_bytes()).await.is_err());
    }
}

#[tokio::test]
#[ignore = "WordPerch Plugins passes a pinned component and transcript to this isolated worker"]
async fn check_a_publisher_transcript_against_its_actual_candidate() {
    fn read(name: &str, maximum: u64) -> Result<Vec<u8>, String> {
        let path = std::env::var(name).map_err(|e| e.to_string())?;
        let file = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if !file.is_file() || file.len() > maximum {
            return Err(format!("Invalid file for {name}"));
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let pin = std::env::var(format!("{name}_SHA256")).map_err(|e| e.to_string())?;
        if pin != wordperch_plugins::package::sha256(&bytes) {
            return Err(format!("Unexpected file digest for {name}"));
        }
        Ok(bytes)
    }
    async fn run() -> Result<(), String> {
        let candidate = read("WORDPERCH_CANDIDATE", 32 * 1024 * 1024)?;
        let scenarios = read("WORDPERCH_SCENARIOS", 256 * 1024)?;
        let manifest = wordperch_plugins::package::manifest(&candidate).map_err(|_| "Bad manifest")?;
        if manifest.harness.is_none() {
            return Err("No harness translator".to_owned());
        }
        replay(candidate, &scenarios).await.map_err(str::to_owned)
    }
    assert_eq!(run().await, Ok(()));
}

#[tokio::test]
async fn a_missing_model_cannot_pass_just_because_the_translator_finished() {
    let transcript = json!({"scenarios":[{
        "name":"lookup",
        "operation":{"model-cache":"{\"models\":[]}"},
        "initial":[{"model":"required-model"},"finished"],
        "steps":[]
    }]});
    let result = replay(candidate(), transcript.to_string().as_bytes()).await;
    assert_eq!(
        result,
        Err("The program transcript no longer produces the expected events.")
    );
}
