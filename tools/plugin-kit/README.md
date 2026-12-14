# Plugin developer kit

Tools for building a WordPerch plugin, written for coding agents ([#110](https://github.com/StevenBuglione/wordperch/issues/110)).
The decision record is [docs/v2.0/platform/plugin-kit.md](../../docs/v2.0/platform/plugin-kit.md).

```bash
tools/plugin-kit/new library my-library      # or: provider, assistant
./gradlew :plugins:my-library:test           # tools/dev/gradlew on the NixOS workstation
tools/plugin-kit/check plugins/my-library
```

Then read the `AGENTS.md` in the new plugin's folder and follow it. `plugin.schema.json` describes `plugin.json`, and
`plugins/samples/` holds one fresh scaffold of each kind.
