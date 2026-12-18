# Publishing a plugin

This guide is for publishers who want server owners to install their WordPerch plugins from a registry ([#95](https://github.com/StevenBuglione/wordperch/issues/95)). A registry is a static JSON index and the plugin packages it lists, served over HTTPS. Each package is signed with your ed25519 key. Owners add your index address and public key in Admin → Plugins → Registries. WordPerch then installs only packages your key signed and that match their listing. The [decision record](plugin-registry.md) explains why it works this way.

Third-party plugins don't ship in WordPerch 1.0. Build against the plugin API in [`plugins/api`](../../../plugins/api), and expect the runtime to move to a Wasm sandbox (#94).

## 1. Make a signing key, once

You need a JDK 17 or later. From a WordPerch checkout:

```bash
java tools/plugins/SignPluginPackage.java keygen publisher.key
```

It writes `publisher.key`, readable only by you, and prints two things:

- your **public key**, 32 bytes in base64, which owners paste into Admin;
- its **key id**, the first 16 hex characters of the SHA-256 of those 32 bytes.

Keep `publisher.key` offline and backed up. Anyone who has it can sign packages as you. If you lose it, owners have to add a new key, and a revocation list is still to come.

## 2. Build the package

A package is your plugin's JAR with its manifest at `META-INF/wordperch/plugin.json`:

```json
{
  "id": "example.lookup",
  "name": "Word lookup",
  "version": "2.0.0",
  "api": 1,
  "apiMinor": 7,
  "main": "example.lookup.LookupPlugin",
  "description": "Defines a word you select.",
  "permissions": ["text:read", "network:dictionary.example.test"]
}
```

Ask only for what the plugin needs. Owners see each permission in plain words:

| Permission | Shown to owners as |
| --- | --- |
| `storage` | Keep its own data on your server |
| `library:read` | Read book titles, authors and details in your library |
| `text:read` | Read passages of books, only as far as each reader has read |
| `network:<host>` | Send requests to `<host>` |

An update that asks for anything new needs the owner's approval again before it installs. Versions must go up: WordPerch refuses a lower version than the one installed. It also refuses a different package for a version it already has, so publish a fix as a new version.

## 3. Sign it

```bash
java tools/plugins/SignPluginPackage.java sign publisher.key word-lookup-2.0.0.jar
```

It prints the `package` and `signature` parts of the index entry. The signed message is the UTF-8 text `wordperch-plugin-package-v1:` followed by the package's SHA-256 in lowercase hex. You can sign with any ed25519 tool that signs that exact message. Sign the final bytes you upload: any change after signing, even re-zipping, makes WordPerch refuse the package.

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
      "description": "Defines a word you select.",
      "publisher": "Example Press",
      "pluginApi": {"min": "1.0", "max": "1.9"},
      "permissions": ["text:read", "network:dictionary.example.test"],
      "package": {"url": "packages/word-lookup-2.0.0.jar", "sha256": "…", "size": 9629},
      "signature": {"key": "2b617182f46d5ef4", "ed25519": "…"}
    }
  ]
}
```

- `id`, `version` and `permissions` must match the package's manifest exactly. Otherwise the install is refused (`package_mismatch`).
- `pluginApi` is the range of WordPerch plugin API versions the package works with, as `major.minor`. `min`'s major must be the server's (1 today); leave `max` out to accept later minors. A server outside the range lists the package as unavailable. If your manifest sets `apiMinor` (the [plugin kit](../../../plugins/kit) writes it), make `min` that version, such as `"1.7"`, so older servers list the package as unavailable instead of refusing it at install.
- `package.url` may be relative to the index. It must be HTTPS when absolute. `size` is the exact byte count, and a download larger than it is cut off and refused.
- List several versions of a plugin if you like. Owners see each one, with any new permissions marked.
- Keep the index under 1 MB and 500 entries.

## 5. Serve it

Put the index and packages on any HTTPS host that serves them directly. WordPerch doesn't follow redirects, so give owners the final address. A mirror is a copy at another address. Owners add it with the same public key, since trust comes from the signatures, not the host.

Then give owners three things: your index address, your public key, and its key id, so they can compare it with what Admin shows.

## What owners and readers see

The owner browses your registry in Admin → Plugins and sees each version's publisher, the key that signed it, whether it fits their server, and its permissions. **Allow and install** grants exactly those permissions. The plugin then shows up in each reader's Settings → Library and server → Plugins. It serves a reader only once they turn it on, including its views, endpoints, metadata suggestions and AI provider. Uninstalling keeps what it stored unless the owner deletes it.
