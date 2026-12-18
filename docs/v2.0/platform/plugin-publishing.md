# Publishing a plugin

This guide is for publishers who want server owners to install their WordPerch plugins from a registry ([#95](https://github.com/StevenBuglione/wordperch/issues/95)). A registry is a static JSON index and the plugin packages it lists, served over HTTPS. Each package is signed with your ed25519 key. Owners add your index address and public key in Admin → Plugins → Registries. WordPerch then installs only packages your key signed and that match their listing. The [decision record](plugin-registry.md) explains why it works this way.

A package is one WebAssembly component for plugin API 2 ([#269](https://github.com/StevenBuglione/wordperch/issues/269)), written in Rust on the `wordperch-plugin` SDK. Start with the [plugin kit](plugin-kit.md): `tools/plugin-kit/new` makes a plugin that already builds and passes the checks below. Third-party plugins don't ship in WordPerch 1.0.

The commands below use `wordperch-plugin`, the command in [`plugins/sdk/cli`](../../../plugins/sdk/cli). From a WordPerch checkout, run it as `tools/dev/cargo run -q --manifest-path plugins/Cargo.toml --bin wordperch-plugin -- <command>`, or install it with `cargo install --locked --path plugins/sdk/cli`.

## 1. Make a signing key, once

```bash
wordperch-plugin keygen publisher.key
```

It writes `publisher.key`, readable only by you, and never over an existing file. It prints two things:

- your **public key**, 32 bytes in base64, which owners paste into Admin;
- its **key id**, the first 16 hex characters of the SHA-256 of those 32 bytes.

Keep `publisher.key` offline and backed up. Anyone who has it can sign packages as you. If you lose it, owners have to add a new key, and a revocation list is still to come. `java tools/plugins/SignPluginPackage.java keygen publisher.key` makes the same kind of key file with only a JDK 17, and either tool signs with a key the other made.

## 2. Build the package

A package is a WebAssembly component of the `wordperch-plugin` world in [`plugins/wit/plugin.wit`](../../../plugins/wit/plugin.wit) (`wordperch:plugin@2.0.0`), with your manifest, `plugin.json`, in a custom section named `wordperch-plugin`:

```json
{
  "id": "example.lookup",
  "name": "Word lookup",
  "version": "2.0.0",
  "api": 2,
  "description": "Defines a word you select. Sends the word to dictionary.example.test.",
  "author": "Example Press",
  "permissions": ["text:read", "network:dictionary.example.test"]
}
```

[`tools/plugin-kit/plugin.schema.json`](../../../tools/plugin-kit/plugin.schema.json) describes every field. `api` is 2; `apiMinor` names a newer minor if the plugin needs one (today's is 0); a JVM `main` class is refused.

- **In a WordPerch checkout**, a plugin made with the kit is built by `plugins/fixtures/build`. Nix builds every package under `plugins/` for `wasm32-unknown-unknown` with pinned nixpkgs' rustc and LLD, offline, and packs it. Yours lands at `plugins/<name>/<plugin id>.wasm`.
- **Anywhere else**, build your crate's library for `wasm32-unknown-unknown` (`crate-type = ["cdylib"]`, `cargo build --release --target wasm32-unknown-unknown`) on the SDK, then pack the module with `wordperch-plugin pack target/wasm32-unknown-unknown/release/word_lookup.wasm plugin.json word-lookup-2.0.0.wasm`. Packing makes the module a component with the same encoder the SDK's bindings come from, and refuses anything the server would refuse.

Then check it as the server will: `wordperch-plugin check word-lookup-2.0.0.wasm` (`tools/plugin-kit/check` in a checkout). The server refuses, with `invalid_plugin` and a reason:

- a file over 64 MiB, a core module instead of a component ("This is a WebAssembly module, not a component."), or a JAR;
- no `wordperch-plugin` section, two of them, or one over 64 KiB;
- a manifest that breaks its rules (the id, name, version, API, permissions and settings);
- an import outside `wordperch:plugin/*`. There is no WASI: a plugin reaches files, the network and the clock only through the host's imports;
- a missing export. The SDK exports all seven interfaces, with empty answers for those a plugin doesn't write.

Ask only for what the plugin needs. Owners see each permission in plain words:

| Permission | Shown to owners as |
| --- | --- |
| `storage` | Keep its own data on your server (also each reader's own rows, `reader-storage`) |
| `library:read` | Read book titles, authors and details in your library |
| `text:read` | Read passages of books, only as far as each reader has read |
| `network:<host>` | Send requests to `<host>` (`*.host` for its subdomains) |
| `events:<kind>` | Receive readers' `<kind>` events in a hook: `book.finished`, `chapter.completed`, `highlight.created`, `note.created`, `quiz.completed` or `book.added` |

An update that asks for anything new needs the owner's approval again before it installs. Versions must go up: WordPerch refuses a lower version than the one installed. It also refuses a different package for a version it already has, so publish a fix as a new version.

## 3. Sign it

```bash
wordperch-plugin sign publisher.key word-lookup-2.0.0.wasm
```

It checks the package as `check` does, refuses to sign one the server would refuse (`--any-file` signs any file), and prints the `package` and `signature` parts of the index entry. `java tools/plugins/SignPluginPackage.java sign publisher.key word-lookup-2.0.0.wasm` prints the same two lines without the check. The signed message is the UTF-8 text `wordperch-plugin-package-v1:` followed by the package's SHA-256 in lowercase hex. You can sign with any ed25519 tool that signs that exact message. Sign the final bytes you upload: any change after signing, even rewriting the manifest section, makes WordPerch refuse the package.

### What WordPerch checks in a signature

A signature is 64 bytes of ed25519 over that exact message, by a key the owner added for your registry, and nothing else verifies. The Rust plugin host (#269) is stricter than the Java server in two cases that no real key or signature can produce, so a package signed with any ed25519 tool is unaffected:

| Case | Java server | Rust server |
| --- | --- | --- |
| A signature longer than 64 bytes, such as 65 | accepted (the extra byte was ignored) | refused |
| A public key of small order, such as the identity point, with any signature | the identity key was accepted with a signature of the identity point and zero | refused |
| A signature whose S isn't reduced (S + L) | refused | refused |
| A signature shorter than 64 bytes | refused | refused |
| A key of order 2 | refused | refused |
| The digest written in capitals | accepted (the message uses the lowercase digest) | accepted |

`tests/fixtures/crypto/plugin-signatures.json` records each case with RFC 8032's published test key.

## 4. Write the index

```json
{
  "format": "wordperch-registry-1",
  "name": "Example plugins",
  "plugins": [
    {
      "id": "example.lookup",
      "name": "Word lookup",
      "version": "2.0.0",
      "description": "Defines a word you select. Sends the word to dictionary.example.test.",
      "publisher": "Example Press",
      "pluginApi": {"min": "2.0"},
      "permissions": ["text:read", "network:dictionary.example.test"],
      "package": {"url": "packages/word-lookup-2.0.0.wasm", "sha256": "…", "size": 96210},
      "signature": {"key": "2b617182f46d5ef4", "ed25519": "…"}
    }
  ]
}
```

- `id`, `version` and `permissions` must match the package's manifest exactly. Otherwise the install is refused (`package_mismatch`).
- `pluginApi` is the range of WordPerch plugin API versions the package works with, as `major.minor`. `min`'s major must be the server's (2); leave `max` out to accept later minors. A server outside the range lists the package as unavailable. If your manifest sets `apiMinor`, make `min` that version, such as `"2.1"`, so older servers list the package as unavailable instead of refusing it at install. Entries for plugin API 1 (JARs) are listed as unavailable: "…this server has 2.0."
- `package.url` may be relative to the index. It must be HTTPS when absolute. `size` is the exact byte count, and a download larger than it is cut off and refused. WordPerch asks for it with `Accept: application/json, application/wasm`.
- List several versions of a plugin if you like. Owners see each one, with any new permissions marked.
- Keep the index under 1 MB and 500 entries.

## 5. Serve it

Put the index and packages on any HTTPS host that serves them directly. WordPerch doesn't follow redirects, so give owners the final address. A mirror is a copy at another address. Owners add it with the same public key, since trust comes from the signatures, not the host.

Then give owners three things: your index address, your public key, and its key id, so they can compare it with what Admin shows.

## Limits

The server runs each plugin in wasmtime and holds every call to these. A plugin that breaks one fails that call (502 `plugin_failed`, or 504 `plugin_timeout` for time and fuel), never the server or another reader's call.

| Limit | Value |
| --- | --- |
| Time (epoch deadline, host calls included) | an endpoint call or view action 30 s, a view render 5 s, a metadata lookup 15 s, a hook delivery 30 s |
| CPU (fuel) | 10^10 units per call, about half a second of tight work; running out counts as a timeout |
| Memory | 16 MiB per instance, one memory and 10,000 table elements (the owner may allow up to 256 MiB with `WORDPERCH_PLUGIN_MEMORY_MB`) |
| Instances | one per caller (each reader, the owner, and the plugin itself for schedules and metadata lookups); at most 32 per plugin, stopped after 10 idle minutes. A call that traps or times out drops its instance, and that caller's next call starts a fresh one |
| HTTP (`http` import) | https only, to granted hosts, no credentials in the address, no redirects; 1 MiB sent, 4 MiB received, 10 s to connect, 30 s in all; `User-Agent: WordPerch-plugin/<id>`; the server's own headers can't be set |
| Storage | keys of 1 to 200 characters, values up to 1,000,000 |
| Logs | each message cut to 2,000 characters |
| Package | 64 MiB; the manifest section 64 KiB |

Keep nothing you need in an instance's memory: it can be stopped between any two calls. Keep it in storage.

## What owners and readers see

The owner browses your registry in Admin → Plugins and sees each version's publisher, the key that signed it, whether it fits their server, and its permissions. **Allow and install** grants exactly those permissions. The plugin then shows up in each reader's Settings → Library and server → Plugins. It serves a reader only once they turn it on, including its views, endpoints, metadata suggestions and AI provider. Uninstalling keeps what it stored unless the owner deletes it.

An owner can also upload a package directly in Admin → Plugins → Install a plugin, unsigned, as the developer path. A JAR built for the retired Java plugin system is refused there with a reason, and one left in the plugins folder is listed as failed: "Built for the Java plugin system. Install its WebAssembly version."
