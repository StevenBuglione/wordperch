# __label__: a WordPerch reading assistant plugin

This guide is for the coding agent building this plugin. Follow it from top to bottom. It was written by
`tools/plugin-kit/new assistant __name__` ([#110](https://github.com/StevenBuglione/wordperch/issues/110),
[#269](https://github.com/StevenBuglione/wordperch/issues/269)). The folder you are in is a Rust crate on the
`wordperch-plugin` SDK. It builds into a WebAssembly component for plugin API 2, and as generated its tests pass and
its package passes the check:

```bash
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package __name__
```

Run that after every change. When it fails, the message names the rule.

## What runs today

A reading assistant writes study questions and chapter summaries about a passage, on a model of the plugin's choosing.
WordPerch (called **core** below) keeps the reader's consent, the spoiler fence, grounding and receipts. It passes the
assistant one passage at a time, only what the reader has reached, after the owner's grant, and checks every quote
against the passage again.

This kind **runs today**. Once the owner approves `text:read` and `storage`, the assistant `__name__` is listed among
the reading providers, and its page appears in each reader's Settings → Plugins. As generated it answers on
`StandInModel`, which quotes the passage's first sentence, so the plugin works end to end before the real model is
wired in.

| File | What it is | Change it? |
|---|---|---|
| `src/assistant.rs` | The assistant: questions and summaries from a `Model`, with every quote checked against the passage. `StandInModel` is the placeholder model. | Yes: write a `Model` for the real model and use it in `src/lib.rs`. |
| `src/views.rs` | A page in Settings → Plugins: each reader's own study choices, in reader storage. | Yes: the choices your assistant needs. |
| `src/lib.rs` | The plugin: `start` declares the assistant and the page; the other methods answer the server's calls. | When you add an assistant, a view or an action. |
| `plugin.json` | The manifest that owners approve, packed into the package. | Yes: author, description, and `network:` hosts if the model is remote. |
| `Cargo.toml` | The crate, a member of the plugins' workspace (`plugins/Cargo.toml`). | Only to add a dependency the workspace already locks. |

## Steps

1. **Write the model client.** Implement `Model` for the real model. Reach it with the SDK's `http::post` (or
   `http::get`), which the server makes for the plugin: https only, to hosts the owner granted as `network:<host>`.
   Add that permission to plugin.json. If the model runs anywhere but the owner's server, declare
   `Destination::Remote` in `start`, so owners and readers see that passages leave the server.
2. **Keep the rules** in "The contract" below. The tests in `src/assistant.rs` check them against a steerable stand-in;
   keep them passing and add one for each new failure your client can meet. Record the model's answers for tests with
   `TestHost::with_answer`; never call a real model from a test.
3. **Adjust the page** in `src/views.rs` and the actions `start` declares. The view catalog
   (`tools/plugin-kit/view.schema.json`, explained in `docs/v2.0/platform/plugin-ui.md`) lists the parts and
   limits.
4. **Fill in plugin.json**: `author`, a `description` that says where passages go, and the exact `network:` hosts.
5. Build, pack and check as below.

## The contract

- **Quote exactly.** Every question and summary carries a quote copied from the passage word for word. Refuse a reply
  whose quote isn't in the passage (`grounded`): the server would drop it anyway.
- **Be honest about readiness.** `assistant_ready` says whether the model answers right now. Core treats an
  assistant that isn't ready as unavailable instead of calling it.
- **Fail without the passage.** An error never repeats the passage, the model's output or a credential.
- **Answer only your own ids.** A call for another assistant id fails.
- **Keep each reader's data theirs.** Use `reader_storage` for anything a reader chooses; it keeps rows under
  `reader/<reader id>/` (`reader/owner/` for the owner). Plain `storage` is shared by every reader.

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
- **Mixing up readers.** Never keep one reader's passages, choices or answers where another reader's call can read
  them.
- **Ungrounded answers.** Never return a question or summary whose quote isn't in the passage word for word.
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

- [ ] The server's own call path gets a question that quotes the passage, and only for this assistant's id
      (`the_server_gets_a_question_that_quotes_the_passage`).
- [ ] Questions and summaries quote the passage exactly (`a_study_question_and_a_summary_quote_the_passage_exactly`).
- [ ] An unreachable model is not ready and its failure doesn't repeat the passage
      (`an_unreachable_model_is_not_ready_and_fails_without_the_passage`).
- [ ] An invented quote or a reply that isn't an object is refused
      (`an_invented_quote_or_a_reply_that_isnt_an_object_is_refused`).
- [ ] The page keeps to the view catalog's limits (`the_page_keeps_to_the_catalogs_limits`), and each reader's and the
      owner's choices stay their own (`each_readers_choices_stay_theirs`, `the_owner_has_choices_of_their_own`).
- [ ] plugin.json passes the kit's check and asks for `text:read` and `storage` (`the_manifest_passes_the_kits_check`,
      `tools/plugin-kit/check`).
- [ ] The package builds and passes the server's package rules (`plugins/fixtures/build`, `tools/plugin-kit/check`).
- [ ] Format and clippy pass (the gate's `guests` step runs both on every plugin in the workspace).

Beyond the tests, check these yourself:

- [ ] `StandInModel` is gone from `src/lib.rs`, and the declared destination says where passages go.
- [ ] The description says where passages go, and `network:` names only the model's hosts, if any.
- [ ] The author is named.
