use super::*;

#[test]
fn antigravity_loads_the_picture_tools_up_front_and_they_fit() {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/harnesses/antigravity/plugin.json"
    );
    let plugin: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    let files = &plugin["harness"]["terminal"]["files"];
    let loaded = &files[".gemini/config/mcp_config.json"]["mcpServers"]["wordperch"]["tools"];
    let mut size = 0;
    for tool in tools(false) {
        assert_eq!(loaded[tool.name]["eager"], true, "{}", tool.name);
        size += tool.name.len() + tool.description.len() + tool.schema.len();
    }
    assert!(size < 12_000, "{size}");
}
