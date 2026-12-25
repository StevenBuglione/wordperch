# Publishing a plugin

This guide is for publishers who want server owners to install their WordPerch plugins from a registry ([#95](https://github.com/StevenBuglione/wordperch/issues/95)). A registry is an ordinary OCI registry, such as GitHub's or GitLab's. It holds your packages and a catalog that lists them, and you sign both with cosign. Owners add your catalog's address and your public key in Admin → Plugins → Registries. WordPerch then installs only packages your key signed and that match their listing. The [decision record](plugin-registry.md) explains why it works this way.

A package is one WebAssembly component for plugin API 2 ([#269](https://github.com/StevenBuglione/wordperch/issues/269)), written in Rust on the `wordperch-plugin` SDK. Start with the [plugin kit](plugin-kit.md): `wordperch-plugin new` makes a plugin that already builds and passes the checks below. WordPerch doesn't review plugins from other registries, so an owner must turn on [developer plugins](wasm-runtime.md#developer-plugins) to run yours.

The commands below use `wordperch-plugin`, the command in [`plugins/sdk/cli`](../../../plugins/sdk/cli). From a WordPerch checkout, run it as `tools/dev/cargo run -q --manifest-path plugins/Cargo.toml --bin wordperch-plugin -- <command>`, or install it with `cargo install --locked --path plugins/sdk/cli`. You also need [cosign](https://github.com/sigstore/cosign) 3, [wkg](https://github.com/bytecodealliance/wasm-pkg-tools) and [oras](https://oras.land).

## 1. Make a signing key, once

```bash
cosign generate-key-pair --output-key-prefix publisher
```

It asks for a password and writes two files:

- `publisher.pub`, your **public key**, which owners paste into Admin;
- `publisher.key`, your private key. Keep it offline and backed up. Anyone who has it and its password can sign packages as you. If you lose it, owners have to add a new key. There is no revocation list yet.

Admin shows a **key id** for each trusted key: the first 16 hex characters of the SHA-256 of its DER form. This prints yours, so owners can compare them:

```bash
openssl pkey -pubin -in publisher.pub -outform DER | sha256sum | cut -c1-16
```

WordPerch accepts cosign's default keys, ECDSA P-256. It checks signatures against the owner's copy of your key alone and never contacts a transparency log. To sign without one, make this file once:

```bash
cosign signing-config create --out offline.json
```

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

[`tools/plugin-kit/plugin.schema.json`](../../../tools/plugin-kit/plugin.schema.json) describes every field. `api` is 2; `apiMinor` names a newer minor if the plugin needs one (today's is 8: `provides`, `service`, `data` and `reads` need 1, a harness's `models`, `sha512`, `files` and `disclosure` need 2, `music`, `thinking` and `backupStorage` need 3, `folders`, `$allowance` in a harness and `$voice` in a terminal's `files` need 4, a program's tool hooks need 5, a harness's `toolResultBytes` needs 6, `opens` in a harness or a voice needs 7, and `facts` needs 8); a manifest that names a `main` class is refused.

- **In a WordPerch checkout**, a plugin made with the kit is built by `plugins/fixtures/build`. Nix builds every package under `plugins/` for `wasm32-unknown-unknown` with pinned nixpkgs' rustc and LLD, offline, and packs it. Yours lands at `plugins/<name>/<plugin id>.wasm`.
- **Anywhere else**, run `wordperch-plugin test` in the plugin's folder. It tests, builds, packs and checks, and leaves the package at `target/wordperch/<plugin id>.wasm`. To do it by hand, build your crate's library for `wasm32-unknown-unknown` (`crate-type = ["cdylib"]`, `cargo build --release --target wasm32-unknown-unknown`) on the SDK, then pack the module with `wordperch-plugin pack target/wasm32-unknown-unknown/release/word_lookup.wasm plugin.json word-lookup-2.0.0.wasm`. Packing makes the module a component with the same encoder the SDK's bindings come from, and refuses anything the server would refuse.

Then check it as the server will: `wordperch-plugin check word-lookup-2.0.0.wasm` (`tools/plugin-kit/check` in a checkout). The server refuses, with `invalid_plugin` and a reason:

- a file over 64 MiB, a core module instead of a component ("This is a WebAssembly module, not a component."), or a Java plugin (`.jar`);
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

## 3. Publish and sign it

Sign in to your registry with `docker login`, `podman login` or `oras login`. Then push the package, which prints its digest, and sign that digest:

```bash
wkg oci push ghcr.io/example/plugins/word-lookup:2.0.0 word-lookup-2.0.0.wasm
```

```bash
cosign sign --yes --key publisher.key --signing-config offline.json ghcr.io/example/plugins/word-lookup@sha256:<digest>
```

`wkg` writes the standard [Wasm OCI layout](https://tag-runtime.cncf.io/wgs/wasm/deliverables/wasm-oci-artifact/): a config of type `application/vnd.wasm.config.v0+json` and one `application/wasm` layer. WordPerch refuses any other layout. The digest covers the package and its manifest section, so any change needs a new push and a new signature.

Make the repository public. WordPerch reads registries without an account.

## 4. Publish the catalog

The catalog is a small signed file that lists your packages. `wordperch-plugin catalog` reads each package, refuses one the server would refuse, and writes its entry. Give the repository without its host, because packages live on the catalog's own registry:

```bash
wordperch-plugin catalog "Example plugins" catalog.json example/plugins/word-lookup@sha256:<digest>=word-lookup-2.0.0.wasm
```

For existing components with no author field, pass `--publisher "Example Press"` to `catalog`. This fills only missing author names. The trusted signing key identifies who signed the release.

It writes:

```json
{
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
      "package": {"repository": "example/plugins/word-lookup", "digest": "sha256:…", "size": 96210}
    }
  ]
}
```

Push it and sign the digest it prints:

```bash
oras push --artifact-type application/vnd.wordperch.plugin.catalog.v1+json ghcr.io/example/plugins:latest catalog.json:application/vnd.wordperch.plugin.catalog.v1+json
```

```bash
cosign sign --yes --key publisher.key --signing-config offline.json ghcr.io/example/plugins@sha256:<digest>
```

- `id`, `version` and `permissions` must match the package's manifest exactly. Otherwise the install is refused (`package_mismatch`).
- `publisher` is your manifest's `author`, which a listed plugin must have.
- `pluginApi` is the range of WordPerch plugin API versions the package works with, as `major.minor`. A server outside the range lists the package as unavailable. The command takes `min` from your manifest. Add `max` by hand only if a later minor breaks the plugin.
- List several versions of a plugin if you like. Owners see each one, with any new permissions marked.
- Keep the catalog under 1 MB and 500 entries.

To release an update, push and sign the new package, write the catalog again with every version you still offer, then push and sign the catalog. Owners see the update the next time they browse.

A mirror is a copy on another registry, signatures included (`oras cp -r` copies them). Owners add it with the same public key, since trust comes from the signatures, not the host.

Then give owners three things: your catalog's address (`ghcr.io/example/plugins`), your public key, and its key id, so they can compare it with what Admin shows.

## Limits

The server runs each plugin in wasmtime and holds every call to these. A plugin that breaks one fails that call (502 `plugin_failed`, or 504 `plugin_timeout` for time and fuel), never the server or another reader's call.

| Limit | Value |
| --- | --- |
| Time (epoch deadline, host calls included) | an endpoint call or view action 30 s, a view render 5 s, a metadata lookup 15 s, a hook delivery 30 s |
| CPU (fuel) | 10^10 units per call, about half a second of tight work; running out counts as a timeout |
| Memory | 16 MiB per instance, one memory and 10,000 table elements (the owner may allow up to 256 MiB with `WORDPERCH_PLUGIN_MEMORY_MB`) |
| Instances | one per caller (each reader, a reader with administration open, the server computer's code, and the plugin itself for schedules and metadata lookups); at most 32 per plugin, stopped after 10 idle minutes. A call that traps or times out drops its instance, and that caller's next call starts a fresh one |
| HTTP (`http` import) | https only, to granted hosts, no credentials in the address, no redirects; 1 MiB sent, 4 MiB received, 10 s to connect, 30 s in all; `User-Agent: WordPerch-plugin/<id>`; the server's own headers can't be set |
| Storage | keys of 1 to 200 characters, values up to 1,000,000 |
| Logs | each message cut to 2,000 characters |
| Package | 64 MiB; the manifest section 64 KiB |

Keep nothing you need in an instance's memory: it can be stopped between any two calls. Keep it in storage.

## What owners and readers see

The owner adds your registry under Admin → Plugins → Custom plugins. Your plugins then show in the marketplace, marked as not reviewed by WordPerch. The owner sees each version's publisher, the key that signed the catalog, whether it fits their server, and its permissions. **Allow and install** grants exactly those permissions. The plugin then shows up in each reader's Settings → Library and server → Plugins. It serves a reader only once they turn it on, including its views, endpoints, metadata suggestions and AI provider. Uninstalling keeps what it stored unless the owner deletes it.

[`tests/integration/plugin_registry.py`](../../../tests/integration/plugin_registry.py) runs these steps with the real tools against a registry on your own machine, then installs and updates the result.

An owner can also upload a package directly in Admin → Plugins → Install a plugin, unsigned. Any plugin WordPerch hasn't reviewed, uploaded or from your registry, needs [developer plugins](wasm-runtime.md#developer-plugins) turned on first. Java plugins are not supported. A `.jar` is refused there with a reason, and one left in the plugins folder is listed as failed: "Built for the Java plugin system. Install its WebAssembly version."
