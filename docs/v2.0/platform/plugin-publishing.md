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

## Independent repository rehearsal

Use a [verified offline SDK](../../../tools/plugin-kit/README.md#offline-sdk). Run the CLI inside the extracted folder.
The repository it creates can be checked out under another extraction of that exact SDK. The tool reads the
SDK identity and inventory digest from the parent folder. Verify the whole archive against your trusted
digest and check SHA256SUMS before use. A repository's own lock alone cannot establish trust.

```bash
wordperch-plugin repo init school-tools
cd school-tools
wordperch-plugin new library school-reference
wordperch-plugin repo validate
wordperch-plugin test --offline plugins/school-reference
```

The last command runs code from the plugin. Use a clean, disposable builder with synthetic data and no
publishing credentials. The configuration connects the plugin to the SDK through relative paths.
The repository starts with empty channels. Review the publisher and plugin author before listing anything.

### Bind a release to its inputs

After pushing the component to a staging registry, record its **OCI manifest** digest in `inputs.json`.
The repeated digits here stand for that digest. Keep registry host names out of artifact paths.

```json
{
  "namespace": "school/tools",
  "revision": 1,
  "minimumHost": "0.1.0",
  "package": {
    "repository": "school/tools/packages/school-reference",
    "digest": "sha256:1111111111111111111111111111111111111111111111111111111111111111"
  },
  "platforms": ["wasm"]
}
```

```bash
wordperch-plugin release prepare inputs.json plugins/school-reference/target/wordperch/school-reference.wasm release.json
wordperch-plugin release check release.json plugins/school-reference/target/wordperch/school-reference.wasm
```

The descriptor is a new file. The command inspects the actual component and records its raw digest,
size, requested permissions and contracts. A harness requires native platforms in order
(`linux-amd64`, `linux-arm64`) and exactly one source of program instructions. Use an immutable `recipe`
reference for a separate program or retain the manifest's embedded supply. An optional `suite` reference
adds checks. Both references follow the same path and digest rules as the package. The CLI checks the
descriptor against the local bytes. It cannot certify that an external registry or test runner is trustworthy.

### Verify an isolated channel

The [channel reader](../../../crates/plugins/src/registry/channel.rs) checks a signed v2 channel, its
publisher-signed descriptor, the publisher-signed Wasm package and an independently signed qualification
statement. Each role has separate keys. The statement's in-toto subject digest covers the exact descriptor
bytes. The qualification policy binds the runner, host, SDK, platform, helper hashes for native runs and a bounded
validity period. All mandatory cases must pass. A caller supplies the last accepted channel serial and digest
to detect rollback and replacement. Use the returned bytes only after the normal owner, block and program
activation checks. The rehearsal API does not install anything.

Run `python3 tests/integration/plugin_registry.py` to exercise the legacy catalog and the channel reader.
This local rehearsal uses disposable keys and synthetic evidence. It checks the transport and trust decisions.
It makes no statement about vendor behavior. A v1 catalog cannot be used as evidence for a v2 release.

## Private pulls

A server administrator can provide an optional `access` object when adding a source. Use the HTTPS admin API on a trusted connection. Set `path` to the narrowest repository prefix covering the index and all of its artifacts. Supply a dedicated pull-only `username` and `secret`, or omit the username for a bearer token. An optional `ca` is a PEM trust root for this source alone. The optional Unix timestamp `expiresAt` stops new pulls at expiry.

For example, a catalog at `registry.example.org/school/science/catalog:beta` may use the prefix `school/science`. It cannot use a credential for `school/music`. A Basic challenge can use an HTTPS token endpoint on the same origin at `/token` or `/oauth2/token`. Private pulls refuse redirects. Registry users must have read permission for signature referrers as well as manifests and blobs. An administrator must enforce read-only privileges at the registry.

Use `PUT /api/v2/admin/plugin-registries/{registry}/access` to rotate the entire object. Use `DELETE` on the same endpoint to erase the local credential and suspend new pulls. Removing the source also removes the encrypted record. Revoke the credential with its issuer separately. No operation removes installed files. An in-flight request may already have authenticated. Do not place passwords in catalog addresses, command lines or review logs.

The server binds the encrypted record to both source ID and URL using the installation key. Keep the existing installation key with the recovery material. A restored database without that key cannot use private sources. Listings only disclose public keys by ID. Owner credentials never form part of a shelf snapshot.

Run `python3 tests/integration/plugin_private.py` with Zot, OpenSSL, mkpasswd, ORAS and cosign on PATH. The rehearsal uses an ephemeral loopback port, a temporary CA, synthetic bcrypt accounts, local signing keys and a new database. It checks signed pulls, rejects other paths, verifies account and certificate failures, restarts, rotates, expires and revokes a grant and checks the installation survives. The separate `plugin_registry.py` rehearsal exercises plain loopback Distribution and the qualification channel.

## Offline shelf snapshots

Start with the reviewed folder containing `shelf.json`, `blocked.json` and each listed component named by plugin ID. Take the source commit and SDK archive digest from the independently reviewed build inputs.

```sh
wordperch-plugin shelf snapshot shelf "$source_commit" "$sdk_sha256" snapshot
wordperch-plugin shelf restore snapshot "$approved_lock_sha256" restored
```

The first command returns the SHA-256 of the lock. Review and pin it separately in the consumer. The restore must use that approved value. A checksum supplied by an untrusted mirror cannot confer publisher trust. Both operations require a fresh destination. Restore verifies the lock, all object hashes, package contracts, plugin identifiers and catalog membership before exposing the directory. A partial download or a changed object leaves the previous shelf alone. These commands never connect to a registry, run a vendor program, approve new permissions or touch reader data.

## Native program qualification

Discovery uses `wordperch_agents::recipes::candidate` with operator-supplied policy. A pinned policy proposes nothing. Revisions, patches and newer versions are progressively broader. The recipe book only considers a trusted document that offers the requested native architecture. A candidate includes the exact plugin, normalized recipe, platform, origin, helper and builder identities. The host independently reconstructs the allowed plan before downloading and refuses a changed executable source, a prebuilt image, additional network access or a withdrawn download approval. The same path handles a program supplied in a manifest and an external recipe. WebAssembly-only releases never enter the native build path.

Publish an optional transcript as a signed OCI artifact with media type `application/vnd.wordperch.plugin.scenarios.v1+json`. The channel verifier pulls it by digest and requires the same publisher as the component. It runs the transcript against the actual WebAssembly translator inside the restricted host. The server uses an independent mandatory evidence policy for the release. A translator cannot produce its own evidence or select the keys. Verify external recipe bytes with the same identity and pass them through the program document validator before a build. Never use a publisher-provided Containerfile.

The [independent worker instructions](https://github.com/StevenBuglione/wordperch-plugins/blob/main/docs/qualification.md) describe synthetic scenarios. Test the host with `tools/dev/cargo nextest run --locked -p wordperch-plugins --test qualification`. Rehearse the native runtime with `python3 tests/integration/agent_engine.py --busybox /path/to/static/busybox /path/to/podman`. It builds locally in a disposable store. Running a vendor binary or proving entitlement is a separate operator-approved lab step. Neither test suffices for a production release.

## Rehearse the Wikipedia cutover

The independent collection builds Wikipedia with the pinned SDK. Set `WORDPERCH_TEST_WIKIPEDIA` to the absolute path of the independent `wikipedia.wasm` when running `tests/integration/plugin_registry.py`. The script compares the complete component with the reviewed shelf, creates an isolated patch candidate and exercises the standard OCI tools on loopback. Test keys exist only for the rehearsal.

Bundled IDs remain reserved even before a plugin has been installed. A registry's own trusted key alone cannot take over a bundled ID. A curated update needs a recognized catalog signature and a separately checked package signature. The marketplace selects a newer reviewed component with the same ID, shows one entry and checks permissions again at install time. Programs with native dependencies use a separate qualification path. The existing registry binding of an installed plugin still limits which source may update it.

The rehearsal checks the untrusted-publisher refusal, a cold install, a reviewed update, retained plugin storage and permissions, return to the previous component and refusal to apply the rejected version automatically. Do not add disposable publishers to the production trust store.

## Offline handoff

The [collection](https://github.com/StevenBuglione/wordperch-plugins) provides `tools/offline snapshot /new/archive --revision COMMIT`. It resolves a local commit, builds the CLI and shelf from that exact revision with Nix offline and records the matching SDK digest. Store the resulting lock digest with the operator's approved release selection. Use `tools/offline restore /archive LOCK_DIGEST /new/recovery` on an already provisioned builder or the standalone CLI on a disconnected host. Keep the previous verified directory and database until the new copy has been verified. The shelf never contains a sign-in profile, private pull grant or native program.

The TLS rehearsal uses separate read and publish credentials. It checks the scope, signed catalog, component, blocked list, recipe and evidence objects, rejects invalid credentials for each, and checks test output for either credential. The recipe and evidence in that transport test are inert JSON fixtures. The independent channel rehearsal verifies the actual signed formats, platform and qualification policy.
