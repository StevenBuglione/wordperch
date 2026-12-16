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

## Run the reader on a disposable server

With Playwright, Chromium and WebKit installed, run the following commands after the server build above.

```sh
tools/dev/flutter-reader
python3 tests/integration/flutter_reader.py
```

The reader uses the same origin and server path prefix as its web host. The build stages a separate web shell, excludes the sample jackets and never copies the comparison controls or Kotlin renders. The server checks the reader marker and the local CanvasKit distribution before startup. Existing installations can still use the Kotlin distribution during qualification.

The browser test signs into the same synthetic account twice. It opens a generated book in page mode, switches to paused focus, plays, saves and resolves a stale checkpoint. Both sessions reload the saved place. The browser accessibility test edits a plain-text annotation and verifies the other browser receives it, then signs out. It rejects external requests and AI mutations. The UI tests cover all comparison sizes. A simulated viewport does not test a physical remote, keyboard, microphone or native auth callback.

## Code map

- `lib/reader/application.dart` scopes presentation state to a session. The browser keeps the owner cookie separate. A reader’s permissions determine available tabs.
- `lib/reader/workspace.dart` and `library_session.dart` hold the active destinations and scoped image cache. Discovery ignores unread recommendations when choosing a resume hero.
- `reading_session.dart`, `page_layout.dart` and `lib/data/reading_journal.dart` separate layout, explicit playback, UTF-16 anchors, minimum reading time and serialized writes. A conflicting save asks which location to keep.
- `annotation_editor.dart` shares `ManuscriptView` with the Playground. The server annotation API stores text. Screen readers use a native multiline field for this text. Rich document persistence still needs its own contract.
- `ask_controller.dart` uses the server’s conversation service. Opening the page requests no generation. Qualification of provider sign-in, model execution, streaming, voice and rich answers remains separate.

The first connected build is an integration checkpoint. Keep the Kotlin clients available for reading and rollback while parity, native storage, downloads, offline recovery, account management, setup and administration are still in progress.
