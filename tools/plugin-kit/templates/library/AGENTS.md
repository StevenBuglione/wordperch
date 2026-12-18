# __label__: a WordPerch library plugin

This guide is for the coding agent building this plugin. Follow it from top to bottom. It was written by
`tools/plugin-kit/new library __name__` ([#110](https://github.com/StevenBuglione/wordperch/issues/110),
[#269](https://github.com/StevenBuglione/wordperch/issues/269)). The folder you are in is a Rust crate on the
`wordperch-plugin` SDK. It builds into a WebAssembly component for plugin API 2, and as generated its tests pass and
its package passes the check:

```bash
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package __name__
```

Run that after every change. When it fails, the message names the rule.

## What runs today

A library plugin lets WordPerch read books from a library service: a server, a folder or an online catalog. WordPerch
(called **core** below) keeps its own readers, positions, highlights and study data. The library only supplies the
catalog and each book's EPUB, for the account each reader links.

Plugin API 2 has **no library extension point yet**. Setup connects libraries only through its built-in kinds until it
can open one from a plugin ([#209](https://github.com/StevenBuglione/wordperch/issues/209)). So this plugin installs,
starts and logs one line. Say so plainly; never promise an owner more than the server does.

The provider itself is a component of the test-only `library-plugin` world in `plugins/wit/library-provider.wit`: the
library contract's 15 operations as typed WIT records, over three imports (the library service, reading a book file it
handed over, and the reader's sink). `plugins/samples-rs/hello-library-contract` implements it and is the one to copy.
It can't link the SDK, because a component carries the worlds of every crate it links. The library contract kit runs it
the way it runs Kavita.

| File | What it is | Change it? |
|---|---|---|
| `src/lib.rs` | The plugin: `start` logs that it is installed and contributes nothing. | When library plugins land (#209). |
| `plugin.json` | The manifest that owners approve, packed into the package. | Yes: author, description, `network:` hosts. |
| `Cargo.toml` | The crate, a member of the plugins' workspace (`plugins/Cargo.toml`). | Only to add a dependency the workspace already locks. |

## Build, pack and check

1. **Test natively**: `tools/dev/cargo test --manifest-path plugins/Cargo.toml --package __name__`. The first run adds
   the crate to `plugins/Cargo.lock`; commit that with it. Tests run on the SDK's `TestHost`, which answers every call
   as the server does, with fake storage, settings, books, a clock and recorded HTTP answers.
2. **Format and lint** as the gate does:
   `tools/dev/cargo fmt --manifest-path plugins/Cargo.toml --package __name__` and
   `tools/dev/cargo clippy --manifest-path plugins/Cargo.toml --package __name__ --all-targets -- -D warnings`.
3. **Build the package**: `plugins/fixtures/build`. Nix builds every plugin under `plugins/` for
   `wasm32-unknown-unknown` with pinned nixpkgs' rustc and LLD, offline, from `plugins/Cargo.lock`. `wordperch-plugin
   pack` makes each one a component with `plugin.json` in its `wordperch-plugin` section. This one lands at
   `__folder__/<plugin id>.wasm`, and its digest goes into `plugins/fixtures/SHA256SUMS`. The development toolchain has
   no Wasm target, so don't try `cargo build --target wasm32-unknown-unknown` yourself.
4. **Check** with the server's rules: `tools/plugin-kit/check __folder__ __folder__/__name__.wasm`. A folder means its
   `plugin.json`. It fails on anything the server would refuse and prints advice a reviewer would give.

## Forbidden

Review catches most of these. Never write code that does them:

- **Logging or returning a secret.** Never log, print or put in an error a credential, an API key, a token or a URL that
  carries one.
- **Reaching hosts outside the manifest.** The `http` import goes only to hosts listed as `network:` permissions, over
  https, with no credentials in the address. Redirects aren't followed. Nothing is downloaded and run, and no telemetry is
  sent.
- **Mixing up readers.** Never keep one account's answers and serve them to another.
- **Reaching past the plugin API.** A package may import only `wordperch:plugin/*`. There is no WASI: no files, sockets,
  environment or threads. The server refuses a package that imports anything else.
- **Using real data in tests.** Real books, real accounts or real keys are forbidden. Use synthetic data and recorded
  answers.

## Limits

The server holds every plugin to these, and a plugin that breaks one fails that call, not the server:

- **Time**: an endpoint call 30 s, a view render 5 s, a metadata lookup 15 s, a hook delivery 30 s. A host call, such as
  an HTTP request, counts toward its deadline.
- **CPU**: 10^10 units of fuel per call, about half a second of tight work. Running out counts as a timeout.
- **Memory**: 16 MiB per instance (the owner may allow up to 256 MiB with `WORDPERCH_PLUGIN_MEMORY_MB`).
- **Instances**: one per caller (each reader, the owner, and the plugin itself for schedules and lookups), at most 32,
  stopped after 10 idle minutes. A call that traps or times out drops its instance; the next call starts a fresh one.
  Keep nothing you need in memory: keep it in storage.
- **HTTP**: 1 MiB sent, 4 MiB received, 10 s to connect, 30 s in all, `User-Agent: WordPerch-plugin/<id>`.
- **Storage**: keys of 1 to 200 characters, values up to a million.
- **Package**: 64 MiB; the manifest section 64 KiB.

## Sign and install

- **For your own server:** in WordPerch, open Admin → Plugins → Install a plugin and upload
  `__folder__/__name__.wasm`. The owner sees the plugin's permissions and approves them, and only then does it start.
  The server must run the WebAssembly plugin host (`WORDPERCH_RUST_PLUGINS`, on by default from the plugin cut-over).
- **Through a registry** ([#95](https://github.com/StevenBuglione/wordperch/issues/95)), the owner adds a registry's
  index URL and trusts its publisher key. To publish, with `wordperch-plugin` run as
  `tools/dev/cargo run -q --manifest-path plugins/Cargo.toml --bin wordperch-plugin --`:
  1. Make a key once with `wordperch-plugin keygen publisher.key`. Keep `publisher.key` outside the repository; never
     commit it.
  2. Sign the package with `wordperch-plugin sign publisher.key __folder__/__name__.wasm`. It checks the package first,
     then prints the entry's `package` (`url`, `sha256`, `size`) and `signature` (`key`, `ed25519`). The signature is
     over `wordperch-plugin-package-v1:<sha256 in hex>`.
  3. Add an entry to the index (`"format": "wordperch-registry-1"`) with the same `id`, `version` and `permissions` as
     plugin.json, plus `name`, `description` and `publisher`, and `"pluginApi": {"min": "2.0"}`.

  The server refuses a package whose hash, signature, id, version or permissions differ from the entry, and one that
  needs a newer plugin API than it has. `docs/v2.0/platform/plugin-publishing.md` has the full format.
- **A plugin an agent builds is the owner's responsibility.** Say so in the description if you publish it.

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The plugin starts and logs that it is installed (`it_starts_and_says_so`).
- [ ] plugin.json passes the kit's check and asks only for the service's `network:` hosts
      (`the_manifest_passes_the_kits_check`, `tools/plugin-kit/check`).
- [ ] The package builds and passes the server's package rules (`plugins/fixtures/build`, `tools/plugin-kit/check`).
- [ ] Format and clippy pass (the gate's `guests` step runs both on every plugin in the workspace).

Beyond the tests, check these yourself:

- [ ] The description says what the plugin sends where, and `network:` names only the service's hosts.
- [ ] The author is named.
