# Signed plugin registry

Decision record for [#95](https://github.com/StevenBuglione/wordperch/issues/95). A server owner can install plugins from a registry they trust. WordPerch checks each package's signature and digest before anything runs. The owner approves what each plugin may do, and each reader then decides whether to use it. The [plugin marketplace](plugin-marketplace.md) lists what WordPerch ships first and these registries second. [Publishing a plugin](plugin-publishing.md) shows publishers how to publish a catalog and sign packages.

[#307](https://github.com/StevenBuglione/wordperch/issues/307) replaced this record's first format, a JSON index over HTTPS (`wordperch-registry-1`) with ed25519 signatures of WordPerch's own, with an ordinary OCI registry and cosign signatures. The approval flow, permission checks, per-reader switches, downgrade refusal, size limits and direct upload are unchanged. The old format is gone: a registry added before this stays listed, and browsing it asks the owner to remove it and add its new address. Plugins already installed keep running. To move one to the new address, uninstall it, which keeps its data, and install it again from there.

WordPerch ships its own reviewed plugins on a [shelf](plugin-marketplace.md#the-shelf), never inside the server ([the rule](plugin-kit.md#every-plugin-is-on-the-plugins-page)), and no third-party ones ([#88](https://github.com/StevenBuglione/wordperch/issues/88)). An owner who turns on [developer plugins](wasm-runtime.md#developer-plugins) can install them from a registry they trust. This record covers the trust chain and the approval flow of the WebAssembly plugin host. A package is one WebAssembly component (`.wasm`). An entry's plugin API range must start at 2; entries for 1.x are listed as unavailable ("…this server has 2.8.").

## Decision

- **The registry is an OCI registry.** Use HTTPS with public repositories or a scoped private pull account. The owner adds the address of a catalog, such as `ghcr.io/example/plugins` (tag `latest` unless given). The catalog is an OCI artifact with one layer of type `application/vnd.wordperch.plugin.catalog.v1+json`. Each entry gives a plugin's id, name, version, description, publisher, plugin API range, the permissions it asks for, and its package's repository on the same registry, manifest digest and size. The catalog's media type and the `wordperch-plugin` manifest section are the only formats of WordPerch's own.
- **A package uses the CNCF Wasm layout**: a config of type `application/vnd.wasm.config.v0+json` and one `application/wasm` layer, as `wkg oci push` writes it. OCI is how plugins are shipped. They still run as WebAssembly components in the plugin host, never as containers.
- **The signatures are cosign's.** The publisher signs the manifest digest of the catalog and of every package with a P-256 key. Cosign 3 stores each signature as a Sigstore bundle that refers to that digest. The server finds it through the registry's referrers API, or the fallback tag when the registry has none (GitHub's answers 404), and checks it with the owner's copy of the public key only.
- **Trust.** The server trusts a registry only through keys the owner added for it in **Your server → Advanced → Custom plugins**. A registry has one to five keys. WordPerch's own key list (`DEFAULT_REGISTRY_KEYS`) is shipped, applies to every registry, and is empty for now. There's no trust on first use: adding a registry means pasting its publisher's public key. A key's id is the first 16 hex characters of the SHA-256 of its DER form.
- **Fetching.** The server uses HTTPS. An anonymous request is the default. A private source uses its own encrypted pull grant. It takes an anonymous token when a registry hands one out. It follows a redirect only to another HTTPS address, because registries keep blobs in separate stores, and checks every byte against its digest. A catalog is capped at 1 MB and 500 entries. A package is capped at the size its entry states and at the plugin host's 64 MiB.
- **Listing.** Browsing a registry checks the catalog's signature against the owner's keys and refuses the whole catalog without one (`registry_unsigned`). It then checks every entry against this server's plugin API version (major and minor) and what is installed. Each entry is marked with one of:
  - **Install**;
  - **Update**: a newer version of a plugin installed from the same registry;
  - **Installed**;
  - **Unavailable**, with a plain reason: made for another plugin API, older than the installed version, an id already used by a plugin from elsewhere, or an incomplete entry.

  Permissions are shown in plain words. Any not granted to the installed version are marked "new in this version".
- **Installing checks everything before anything runs.** The server checks the package's own signature before downloading it, then downloads it by digest and reads the package's manifest and requires the entry's id, version and permissions. Only then does it hand the package to the plugin host. It's refused when:
  - what arrives doesn't match its digest (`package_tampered`);
  - it isn't in the Wasm layout (`invalid_plugin`);
  - the signature is missing, invalid or by an untrusted key (`package_unsigned`);
  - the manifest disagrees with the listing (`package_mismatch`);
  - the API range doesn't fit (`plugin_api_mismatch`);
  - it's a downgrade (`plugin_downgrade`);
  - the id belongs to an uploaded plugin or another registry's (`plugin_id_taken`);
  - WordPerch hasn't reviewed the package and **Developer plugins** is off (`developer_plugins_off`).
- **Approval is exactly what the owner saw.** The install request carries the permission list shown to the owner. The server installs only if it equals the listing's current list (`permissions_changed` otherwise) and grants exactly that. So an update that asks for more needs a new approval of the whole new list, and one that asks for the same installs as an update. Each install records its registry, version, digests, signing key, publisher and permissions.
- **Each reader turns a plugin on for themselves.** A plugin from a registry is available, not on. It reaches a reader only once they turn it on in **Settings → Library & downloads**, under Plugins. That covers its home and book views, its endpoints, its metadata suggestions and its AI provider. Turning it off stops it at their next request. This holds only for plugins from an added registry. Plugins from the [shelf](plugin-marketplace.md#the-shelf), such as Kavita, and plugins the owner uploads work for the whole household once the admin allows them.
- **Uninstalling keeps data.** Removing a plugin keeps what it stored and readers' choices to use it, so reinstalling brings it back as they left it. The owner can choose **Remove and delete data**, which deletes both. Removing a registry forgets it and its keys. Plugins already installed from it keep running.
- **Children.** A reader's choice is among plugins the owner already approved, and the owner's [permissions](../../../crates/accounts/src/permissions.rs) for that reader still apply. AI providers need both the owner's grant and the reader's choice. Approving per reader is Later.

## Answers to the research questions

- **Who runs the default registry?** Nobody yet. On December 23, 2026 the owner chose GitHub's container registry as the place for WordPerch's own ([#313](https://github.com/StevenBuglione/wordperch/issues/313)). Nothing is published there, and who keeps its signing key is open. WordPerch ships an empty key list, so no registry is trusted by default. Until there is one, reviewed plugins come with the server, on the [shelf](plugin-marketplace.md#the-shelf). When a WordPerch-run registry exists, its key goes in that list and a release ships it.
- **How are other registries added, and how is a catalog mirrored?** The owner adds a catalog's address and its publisher's public key under Custom plugins. Because trust sits in the package signatures, a mirror is a copy on another registry, signatures included, with the same key.
- **Children's accounts.** Readers, including children, can only turn on what the owner approved, under the permissions the owner set for them. A per-reader allowlist is Later.
- **Screens.** **Your server → Plugins** is the [marketplace](plugin-marketplace.md#in-the-app). Registries are in **Your server → Advanced → Custom plugins**: add one (name, registry address, public key), browse it, and Install, Update or see why not. **Settings → Library & downloads** has the reader's own list: the approved registry plugins with their publisher and what each may do, each with a switch. Neither appears on a TV.

## Alternatives considered

- **Our own format.** The first version had its own index, signature message and download code. It worked, but publishers needed our tools to sign and a web host set up by hand, and the coming recipes for AI programs (#307) would have needed the same again. Standard registries and tools do all of it.
- **TUF, or Sigstore's identities and public log.** TUF protects against freeze and rollback attacks on the catalog. Sigstore can tie signatures to an identity and a public log. Both need online services a household server and a small publisher don't have, so WordPerch uses cosign with a plain key. It already refuses downgrades, and the recorded manifest digest catches a changed package for the same version (`package_changed`). Revisit when there's a WordPerch-run registry with several publishers.
- **The `sigstore` crates.** `sigstore` 0.16 says it isn't stable before 1.0. `sigstore-verify` 0.18 brings certificate, log and timestamp checks a plain key doesn't use, and a second TLS crypto library as an option. The check WordPerch needs is one P-256 signature over one JSON statement, so [`signing`](../../../crates/artifacts/src/signing.rs) does it with `ring`, which the server already ships. `oci-client` 0.20 is the registry client, on the server's own TLS settings, size caps and redirect rule.
- **Signing only the packages, or only the catalog.** Signing packages keeps mirrors verifiable. Signing the catalog keeps its descriptions, permissions and versions the publisher's own. Both are signed.
- **Automatic updates.** Still never for a plugin from an added registry, so a compromised publisher key can't push code by itself. This record first said the same for every plugin. [#316](https://github.com/StevenBuglione/wordperch/issues/316) added an overnight job for reviewed ones, which is off until the owner turns it on. [Why it changed, and what has to exist before it can be on by default](plugin-marketplace.md#automatic-updates).
- **No separate setting for unreviewed plugins.** This record first said a developer mode adds nothing while only the owner can upload. [#309](https://github.com/StevenBuglione/wordperch/issues/309) reversed that: anyone may write a plugin, so an owner should decide once, knowingly, to run code WordPerch hasn't reviewed. See [Developer plugins](wasm-runtime.md#developer-plugins).
- **Readers installing plugins themselves.** Rejected: the owner approves once for the household, and readers choose among approved plugins.

## Dependencies

- Builds on the [plugin host](../../../crates/plugins) and its permission approval (migration V30).
- 1.0 ships no third-party plugins (#88). Running one needs the owner's [developer plugins](wasm-runtime.md#developer-plugins) setting (#309).

## Block lists

A registry can publish a [block list](plugin-marketplace.md#block-list) as the tag `blocked` beside its catalog: an OCI artifact with one layer of type `application/vnd.wordperch.plugin.blocked.v1+json`, signed with the same key. It can stop only that registry's own plugins, and an older list is never accepted over a newer one.

## Storage

Migration V63 adds four tables, and V89 changes two of them for OCI registries:

- `plugin_registry` and `plugin_registry_key`: registries and their keys, deleted together. A key is a 65-byte P-256 point; the 32-byte keys of the first format are kept and verify nothing.
- `plugin_registry_install`: what each registry install recorded. V89 adds the package's manifest digest, empty for an install from before it.
- `plugin_reader_choice`: each reader's choices, deleted with the reader's profile.

## Verification

**A signature verifies offline.** Before any of this was built, cosign 3.1.3 signed a package in a local registry (distribution 3.1.2) with `cosign generate-key-pair`'s key and no transparency log. The check ran in a network namespace with no interfaces. It accepted the right key, and refused another key, another package's digest and a changed statement. `tests/fixtures/plugins/cosign` keeps that signature and both public keys, and `crates/artifacts/tests/signing.rs` repeats the check.

**Shared code.** The OCI client, the cosign verifier and their limits are in [`crates/artifacts`](../../../crates/artifacts), which [recipes for AI programs](agent-recipes.md) use too.

**The standard tools, end to end.** `tests/integration/plugin_registry.py` starts a disposable registry on this machine. It publishes two synthetic Greeter releases and each shelf package with `wkg`, generates separate catalogs with the SDK, pushes them with `oras` and signs with `cosign`. Greeter exercises upgrades independently of shipped plugin versions. The shelf check browses and installs every packaged plugin in an isolated test host without starting any native programs. It also checks that an unsigned catalog, another publisher's key and a downgrade are refused. The original Open Library test passed on NixOS (x86-64) on 2026-12-21 with cosign 3.1.3, oras 1.3.5, wkg 0.15.1 and distribution 3.1.2. No hosted registry has been tried: nothing has been published.

The host's registries (`wordperch_plugins::registry`) are tested against the loopback stand-in `wordperch_testkit::registry` in `crates/plugins/tests/registry.rs` and `tests/registry_host.rs`, with synthetic greeter packages and a key made in the test. They never fetch a real registry. They cover:

- adding and removing a registry, and that only the owner may;
- refusing a catalog, and a package, that is unsigned or signed by another key, for another digest or with a changed signature;
- listing an incompatible package;
- refusing a tampered, oversized or mislabelled package, one whose manifest disagrees with its listing, a changed permission list and an id taken by an uploaded plugin;
- installing, then alice's turn-on reaching endpoints and views while bob gets nothing;
- an update with the same permissions, and a downgrade refused;
- an update with a new network permission that needs the new list;
- uninstalling that keeps data, and uninstalling with deletion;
- an AI provider needing both the owner's grant and the reader's choice.

The upgrade walk checks the tables.


## Pinning a qualified channel

The owner can include a `channel` object in the registry creation request. The source URL points at the signed selection tag. The usual `publicKeys` are publisher keys. The optional `access` grant applies to all objects under the allowed path. Access rotation and revocation keep the separate trust policy. Without a channel, existing v1 catalogs keep working.

| Field | Operator input |
| --- | --- |
| namespace, name | Repository prefix and signed channel name |
| plugins | One to 32 distinct plugin IDs to show from this source |
| curators, verifiers | One to five cosign public keys per role, disjoint from each other and the publisher |
| maximumAge | Maximum lifetime of both statement and selection in seconds, at most 90 days |
| host, sdk, runner, policy | SHA-256 hex pins for the approved build and evaluation inputs |
| helpers | Omit on a portable Wasm source. For native adapters, pin the local helper bundle for the supported Linux architecture. |

A source resolves one coherent publisher, curator and channel revision for its chosen IDs. Use separate selections for a portable catalog and native platform policy. An invalid selection is unavailable. The server does not retry it as v1. The approval receipt binds the verified channel digest and signer as well as the listing. Channel installs require the marketplace review flow. Automatic activation is refused. Removing the source forgets the policy and grant and retains the channel high-water mark. For rollover, authorize both key generations during a bounded overlap. The integration check removes and re-adds a disposable source to verify the new trust set.

The [collection procedure](https://github.com/StevenBuglione/wordperch-plugins/blob/main/docs/promotion.md) exercises a local Distribution mirror. The independent publisher, verifier and curator are temporary test principals. The runner requires the complete platform set, replays declared scenarios and checks the exact component, descriptor, evidence and recipe. It copies each object under a digest retention tag before its referrers. This also repairs a deleted subject whose signature still exists. A durable checkpoint blocks older or conflicting promotions. The mirror must verify before the visible tag changes. Signed block lists and local runtime policy still apply to installation. Production authority stays unset. Hosted qualification is tracked separately in [#406](https://github.com/StevenBuglione/wordperch/issues/406).

## Later

- Expiry for legacy v1 catalogs. Use a channel when freshness is required.
- A per-reader allowlist for children.
