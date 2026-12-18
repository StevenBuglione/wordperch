# Signed plugin registry

Decision record for [#95](https://github.com/StevenBuglione/wordperch/issues/95). A server owner can install plugins from a registry they trust. WordPerch checks each package's signature and digest before anything runs. The owner approves what each plugin may do, and each reader then decides whether to use it. [Publishing a plugin](plugin-publishing.md) shows publishers how to build an index and sign packages.

Third-party plugins still don't ship in 1.0 ([#88](https://github.com/StevenBuglione/wordperch/issues/88)). This slice builds the trust chain and the approval flow on today's plugin host. Moving plugins into the WebAssembly host ([#94](https://github.com/StevenBuglione/wordperch/issues/94), done in [#269](https://github.com/StevenBuglione/wordperch/issues/269)) changed none of it but three details: a package is one WebAssembly component (`.wasm`) instead of a JAR, an entry's plugin API range must start at 2 (entries for 1.x are listed as unavailable, "…this server has 2.0."), and the server asks for packages with `Accept: application/json, application/wasm`. The signature, index format, trust, approval and readers' choices are unchanged.

## Decision

- **The registry is a static index.** It's a JSON file served over HTTPS (format `wordperch-registry-1`). Any web host or object store can serve it, and a mirror is just a copy. Each entry gives a plugin's id, name, version, description, publisher, plugin API range, the permissions it asks for, and its package's address, SHA-256 and size. It also carries an ed25519 signature over the package digest. The index itself isn't signed. Every package is, and its manifest must match its entry (see below), so a changed index can hide a package but can't slip in a different one.
- **The signature.** A publisher signs the UTF-8 bytes of `wordperch-plugin-package-v1:` followed by the package's SHA-256 in lowercase hex. The prefix keeps a package signature from being reused for anything else. An entry names the signing key by its id: the first 16 hex characters of the SHA-256 of the 32 raw public-key bytes.
- **Trust.** The server trusts a registry's packages only when they're signed by a key the owner added for that registry in Admin → Plugins → Registries. A registry has one to five keys. WordPerch's own key list (`DEFAULT_REGISTRY_KEYS`) is shipped, applies to every registry, and is empty for now. There's no trust on first use: adding a registry means pasting its publisher's public key.
- **Fetching.** The server reads registries and packages only over HTTPS and follows no redirects. Package addresses resolve relative to the index. The index is capped at 1 MB and 500 entries. A package is capped at the size its entry states and at the plugin host's 64 MiB.
- **Listing.** Browsing a registry checks every entry against the owner's keys, this server's plugin API version (`PluginApi.MAJOR.MINOR`) and what is installed. Each entry is marked with one of:
  - **Install**;
  - **Update**: a newer version of a plugin installed from the same registry;
  - **Installed**;
  - **Unavailable**, with a plain reason: not signed by a trusted key, made for another plugin API, older than the installed version, an id already used by a plugin from elsewhere, or an incomplete entry.

  Permissions are shown in plain words. Any not granted to the installed version are marked "new in this version".
- **Installing checks everything before anything runs.** The server downloads the package and compares its SHA-256 with the entry's in constant time. It checks the signature again, then reads the package's manifest and requires the entry's id, version and permissions. Only then does it hand the package to the plugin host. It's refused when:
  - the digest differs (`package_tampered`);
  - the signature is missing, invalid or by an untrusted key (`package_unsigned`);
  - the manifest disagrees with the listing (`package_mismatch`);
  - the API range doesn't fit (`plugin_api_mismatch`);
  - it's a downgrade (`plugin_downgrade`);
  - the id belongs to an uploaded plugin or another registry's (`plugin_id_taken`).
- **Approval is exactly what the owner saw.** The install request carries the permission list shown to the owner. The server installs only if it equals the listing's current list (`permissions_changed` otherwise) and grants exactly that. So an update that asks for more needs a new approval of the whole new list, and one that asks for the same installs as an update. Each install records its registry, version, digest, signing key, publisher and permissions.
- **Each reader turns a plugin on for themselves.** A plugin from a registry is available, not on. It reaches a reader only once they turn it on in Settings → Library and server → Plugins. That covers its home and book views, its endpoints, its metadata suggestions and its AI provider. Turning it off stops it at their next request. Plugins the owner uploads directly keep working for the whole household as before; that's the developer path. Bundled plugins, such as the Kavita library provider, aren't registry plugins and are unaffected.
- **Uninstalling keeps data.** Removing a plugin keeps what it stored and readers' choices to use it, so reinstalling brings it back as they left it. The owner can choose **Remove and delete data**, which deletes both. Removing a registry forgets it and its keys. Plugins already installed from it keep running.
- **Children.** A reader's choice is among plugins the owner already approved, and the owner's [permissions](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/auth/ReaderPermissions.kt) for that reader still apply. AI providers need both the owner's grant and the reader's choice. Approving per reader is Later.

## Answers to the research questions

- **Who runs the default registry?** Nobody yet. WordPerch ships an empty key list, so no registry is trusted by default. When a WordPerch-run registry exists, its key goes in that list and a release ships it.
- **How are other registries added, and how is the index mirrored?** The owner adds an index address and its publisher's public key in Admin. Because trust sits in the package signatures, a mirror is a plain copy at another address with the same key.
- **Children's accounts.** Readers, including children, can only turn on what the owner approved, under the permissions the owner set for them. A per-reader allowlist is Later.
- **Screens.** Admin → Plugins lists installed plugins, then Registries: add one (name, index address, public key), browse it, and Install, Update or see why not. Settings → Library and server → Plugins lists the approved plugins with their publisher and what each may do, each with a switch. Neither appears on a TV. The catalog scenes are `plugins-registry` and `plugins-reader`.

## Alternatives considered

- **TUF or Sigstore.** TUF protects against freeze and rollback attacks on the index, with role separation and threshold signing. Sigstore ties signatures to an identity and a transparency log. Both need infrastructure, online services or both that a household server and a small publisher don't have. WordPerch already refuses downgrades, and a pinned installed digest catches a changed package for the same version (`package_changed`). Revisit when there's a WordPerch-run registry with several publishers.
- **Signing the index rather than each package.** That proves the list is current, but it leaves packages unverifiable once copied. Signing each package lets mirrors and copies stay verifiable. Signing the index too could be added on top.
- **Automatic updates.** Not now. Every install and update is the owner's action, so a compromised publisher key can't push code by itself.
- **Developer mode for unsigned files.** Uploading a package in Admin stays the developer path, as it was before (a WebAssembly component since #269; a JAR is refused there with a reason). A separate mode adds nothing while the owner is the only one who can upload.
- **Readers installing plugins themselves.** Rejected: the owner approves once for the household, and readers choose among approved plugins.

## Dependencies

- Builds on the [plugin host](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/plugin-host) and its permission approval (migration V30).
- Doesn't need #94: the same checks apply when packages become Wasm modules.
- Third-party plugins stay out of 1.0 (#88).

## Storage

Migration V63 adds four tables:

- `plugin_registry` and `plugin_registry_key`: registries and their raw 32-byte keys, deleted together.
- `plugin_registry_install`: what each registry install recorded.
- `plugin_reader_choice`: each reader's choices, deleted with the reader's profile.

## Verification

[PluginRegistryTest](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/PluginRegistryTest.kt) runs a stand-in registry on loopback with synthetic greeter packages and a key made in the test. It never fetches a real registry. It covers:

- adding and removing a registry, and that only the owner may;
- listing a signed, an untrusted, an unsigned and an incompatible package;
- refusing a tampered package, a mislabelled one, a changed permission list and an id taken by an uploaded plugin;
- installing, then alice's turn-on reaching endpoints and views while bob gets nothing;
- an update with the same permissions, and a downgrade refused;
- an update with a new network permission that needs the new list;
- uninstalling that keeps data, and uninstalling with deletion;
- an AI provider needing both the owner's grant and the reader's choice.

The upgrade walk checks the new tables. [The signing tool](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/tools/plugins/SignPluginPackage.java) was checked against the server's verification on a synthetic package.

Since #269 the Rust host's registries (`wordperch_plugins::registry`) cover these cases against the loopback stand-in `wordperch_testkit::registry` in `crates/wordperch-plugins/tests/registry.rs` and `tests/registry_host.rs`. `wordperch-plugin sign` and `SignPluginPackage.java` print identical lines for the same key and package, and `tests/fixtures/crypto/plugin-signatures.json` records where the Rust host is stricter ([Publishing a plugin](plugin-publishing.md#what-wordperch-checks-in-a-signature)).

## Later

- A revocation list for keys and versions.
- Signing the index as well, with an expiry.
- Owner-chosen automatic updates when no new permissions are asked.
- A per-reader allowlist for children.
