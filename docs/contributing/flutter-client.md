# Flutter client port

Follow [#252](https://github.com/StevenBuglione/wordperch/issues/252) for the current qualification status. The [interactive review](../../apps/flutter/README.md) uses synthetic data. Keep release and household packaging on the established path until the cutover checks in [#253](https://github.com/StevenBuglione/wordperch/issues/253) pass.

## Who owns each decision

| Boundary | Responsibility |
| --- | --- |
| Kotlin server | Authorization, SQLite migrations, accounts, Kavita access, canonical text and manifests, confirmed reading reach, revision checks and provider qualification |
| Dart domain | UTF-16 offsets, complete-character boundaries, reattaching places on an edition change, streaks, series gaps and shelf rules, tested against shared examples |
| Dart data | Scoped HTTP transport, conditional writes, catalog, content integrity, notes and progress. All paths and verbs derive from the checked-in v2 contract. A generated operation does not imply a complete feature. |
| Browser | Same-origin requests and HttpOnly session storage |
| Native | Origin-bound cookie store with an injected vault. The integration probe uses ephemeral memory. Platform vaults need separate device checks. |
| Editor | AppFlowy Editor with WordPerch block builders. An annotation’s quoted passage, offsets, revision and text remain separate from structured Notebook documents. |

The client checks edition identity, contiguous block boundaries and the digest of each block before using the text. Saving a location and acknowledging what someone read are separate operations. A stale revision returns the other location to the caller. A retry of an uncertain save uses the original key. A reading writer acknowledges forward batches with an epoch, increasing sequence and operation UUID.

## Verify locally

Use the pinned Flutter SDK from `tools/dev/flutter-review` on PATH, with a JDK for the server probe. From the repository root run

```sh
tools/dev/flutter-review check
./tools/verify fixture-parity
tools/dev/gradlew :services:server:distZip :apps:web-kmp:verifyWebDistribution
python3 tests/integration/flutter_contract.py
```

The probe launches an isolated server with a temporary database, synthetic upstream and generated multi-block book. It checks sign-in and restart, catalog, chapter verification, idempotent writes, stale progress, reading evidence, note revisions and logout. It requires no household configuration or external service account.

After an intentional contract change regenerate the route table from `apps/flutter` with `dart run tool/generate_routes.dart`. The check command compares the generated output byte for byte. Keep adapters small and test actual responses through the server, including errors and empty replies.
