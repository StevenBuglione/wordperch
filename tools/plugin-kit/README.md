# Plugin developer kit

Tools for building a WordPerch plugin, written for coding agents ([#110](https://github.com/StevenBuglione/wordperch/issues/110)).
Since [#269](https://github.com/StevenBuglione/wordperch/issues/269) a plugin is a Rust crate on the `wordperch-plugin`
SDK (`plugins/sdk/rust`) that builds into a WebAssembly component for plugin API 2. The decision record is
[docs/v2.0/platform/plugin-kit.md](../../docs/v2.0/platform/plugin-kit.md).

```bash
tools/plugin-kit/new assistant my-assistant     # or: library, provider
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package my-assistant
plugins/fixtures/build                          # builds every package, plugins/my-assistant/my-assistant.wasm included
tools/plugin-kit/check plugins/my-assistant plugins/my-assistant/my-assistant.wasm
```

Then read the `AGENTS.md` in the new plugin's folder and follow it.

| File | What it is |
|---|---|
| `new` | Scaffolds a plugin from `templates/<kind>` into `plugins/<name>` and adds it to the plugins' Cargo workspace. |
| `check` | Runs `wordperch-plugin check` (`plugins/sdk/cli`): the server's manifest and package rules and the kit's advice. |
| `plugin.schema.json` | JSON Schema for `plugin.json`, plugin API 2. Tests keep it equal to the host's rules and the SDK's fields. |
| `view.schema.json` | JSON Schema for a plugin view's tree ([Plugin UI as data](../../docs/v2.0/platform/plugin-ui.md)). |
| `templates/` | One crate per kind, with its tests and guide. `tests/integration/test_plugin_kit.py` scaffolds, builds, packs and checks each. |

`plugins/samples-rs/` holds the WebAssembly samples. The JAR samples in `plugins/samples/` and the Kotlin checker in
`plugins/kit/` belong to the retired Java plugin system, kept for the rollback until M10 removes them.
