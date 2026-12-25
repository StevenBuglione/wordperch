use super::*;

#[test]
fn antigravity_loads_the_picture_tools_up_front_and_they_fit() {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/contract-fixtures/wordperch-antigravity.json"
    );
    let plugin: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    let files = &plugin["harness"]["terminal"]["files"];
    let loaded = &files[".gemini/config/mcp_config.json"]["mcpServers"]["wordperch"]["tools"];
    let mut size = 0;
    for tool in tools(false) {
        assert_eq!(loaded[tool.name]["eager"], true, "{}", tool.name);
        size += tool.name.len() + tool.description.len() + tool.schema.len();
    }
    for name in [wordperch_voice_api::GO_ON, wordperch_voice_api::FINISH] {
        assert_eq!(loaded[name]["eager"], true, "{name}");
        let hooks = files[".gemini/config/hooks.json"].to_string();
        assert_eq!(hooks.matches(&format!(" mcp_wordperch_{name}")).count(), 2, "{name}");
    }
    assert!(size < 12_000, "{size}");
}
