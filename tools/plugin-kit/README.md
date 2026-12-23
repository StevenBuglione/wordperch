# Plugin developer kit

Tools for building a WordPerch plugin, written for people and for coding agents. A plugin is a Rust crate on the
WordPerch SDK that builds into a WebAssembly component for plugin API 2. The decision record is
[docs/v2.0/platform/plugin-kit.md](../../docs/v2.0/platform/plugin-kit.md).

## Anywhere

You need Rust from [rustup](https://rustup.rs) and the `wordperch-plugin` command. You don't need a WordPerch checkout.

```bash
wordperch-plugin new reading-aloud my-voice
cd my-voice
wordperch-plugin test
```

`test` checks `plugin.json`, runs the tests, builds the package and checks it with the server's rules. If something is
wrong, it says what to change. If not, the package is at `target/wordperch/my-voice.wasm`, ready to install.

The SDK and the command aren't on crates.io yet. Until they are, install the command from a checkout with
`cargo install --locked --path plugins/sdk/cli`, and add `--sdk <checkout>/plugins/sdk` to `new`. `--sdk` also takes a git
address.

| Kind | What it makes |
|---|---|
| `library` | Connects a library server that speaks the WordPerch Library Protocol. Change it for any other server. |
| `reading-aloud` | Reads books aloud with a speech service that offers the common `v1/audio/speech` API. |
| `background-music` | Plays music while someone reads, from a music server you run. Change it for any other source. |
| `backup-storage` | Keeps WordPerch's encrypted backup copies on a storage service. The app offers only the built-in S3 storage yet. |
| `agent-harness` | Runs an AI vendor's own program in WordPerch's sandbox, with the reader's own sign-in. |
| `assistant` | Writes study questions and chapter summaries, on a stand-in model until you add yours. |
| `provider` | Installs, starts and logs one line. No server runs AI providers from plugins yet. |

Read the `AGENTS.md` in the new folder next.

## In this repository

```bash
tools/plugin-kit/new reading-aloud my-voice      # into plugins/my-voice, in the plugins' workspace
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package my-voice
plugins/fixtures/build                          # builds every package, plugins/my-voice/my-voice.wasm included
tools/plugin-kit/check plugins/my-voice plugins/my-voice/my-voice.wasm
```

| File | What it is |
|---|---|
| `new` | Runs `wordperch-plugin new` for this repository's `plugins/` workspace. |
| `check` | Runs `wordperch-plugin check`: the server's manifest and package rules and the kit's advice. |
| `plugin.schema.json` | JSON Schema for `plugin.json`, plugin API 2. Tests keep it equal to the host's rules and the SDK's fields. |
| `view.schema.json` | JSON Schema for a plugin view's tree ([Plugin UI as data](../../docs/v2.0/platform/plugin-ui.md)). |
| `templates/` | A link to the shared Cargo.toml, which the architecture tests read. The templates are in `plugins/sdk/cli/templates`. |

## Add a kind

Add a folder to `plugins/sdk/cli/templates` with a `kind.json`, a `plugin.json`, an `AGENTS.md` and `src`. The command
finds it and lists it, and `tests/integration/test_plugin_kit.py` builds it inside and outside the repository. Its first
two letters must differ from the other kinds', because that test names plugins by them.
