# Flutter clients

The [server-backed reader](../../docs/contributing/flutter-client.md) builds from `lib/reader_main.dart` with `tools/dev/flutter-reader`. Run development and upgrade checks against disposable data. For Android, TV and Apple development, see the [native build and upgrade checks](../../docs/contributing/flutter-client.md#native-checks). The reader and the Playground share UI components, typography and the AppFlowy editor. The Playground has its own entry point and synthetic state.

## Flutter Playground

Run `tools/dev/flutter-review check` from the repository root for a locked restore, analysis, formatting and widget tests. For the full tap-label audit, run `flutter test --no-pub tool/playground_semantics_test.dart` from `apps/flutter` after the restore. This audit checks visible tap targets at each direct entry point. Keyboard navigation, reading order and screen-reader behavior need separate checks.

[Migration plan](../../docs/contributing/flutter-migration.md) · [Playground parity #251](https://github.com/StevenBuglione/wordperch/issues/251) · [Review #250](https://github.com/StevenBuglione/wordperch/issues/250)

This is a synthetic, in-memory design comparison. The left pane uses catalog renders from Kotlin commit `0fc2f152`. The right pane runs actual Dart widgets using the same fonts and cover fixtures. The shell scales the selected viewport so both panes fit. Switch to **Flutter** to interact at a larger size, or **Kotlin** to inspect the reference alone. Narrow screens default to Flutter.

Press **Play** to advance through the scene list. The scene picker groups related tasks. Start with the eight overview scenes, or jump to a specific section. Interacting inside Flutter pauses the tour. Each scene starts from a sample state. Selecting another book or editing a note affects Flutter only. The frozen reference always shows its original sample. Reloading, restarting or changing displays discards the in-memory session. Use fictional text.

For a standalone, size-adaptive window open [the client](http://127.0.0.1:19199/flutter/index.html) after building. Add `?route=series&id=15` for Signal Fire or `?route=find&tv=1` in a TV-sized viewport. Each tab keeps its own history. The [architecture guide](../../docs/contributing/flutter-architecture.md) describes the migration boundaries.

## Notebook review

The scene menu has five Notebook tours with 40 stops, plus the five Ask tours with 55 stops. Each stop seeds an independent fictional example. Press Play for the scripted progression or pause to explore. Changes made by hand stay in the current session. A new stop replaces them.

| Task | Manual route |
| --- | --- |
| Write | Start a new Inbox page, enter a title and text, use Format for cross-paragraph selection, then Insert to add a passage, a link and a table. Open the outline to jump or reorder. |
| Edit together | Use Ask in the editor toolbar. Try a section, a question and a link. Review each change while typing in the document. Interrupt or apply selected changes. Undo last edit removes unchanged suggestions. The voice surface accepts simulated instructions and typed dictation only. |
| Organize | Search for “hour after the bell”. Save a search, combine topic and book filters, select several pages, tag them or put them in a collection. Collections share the originals. |
| Research | Use the research view to compare sources, switch to a timeline or an idea map, annotate and edit connections. In Ask, save a study guide with its comparison and reopen the thread from page options. |
| Remember | In page options make a card. Review, reveal, inspect the source and rate it. The TV uses a separate sample deck. Private stops move to a simulated phone. |

## Run locally

Use Flutter stable with Dart 3.10+ and the locked dependencies. This build was checked with Flutter 3.47.4 and Dart 3.13.3. The Kotlin renders use the [catalog build environment](../../docs/tv-redesign/ux-lockdown-handoff.md). The comparison requires a clean checkout of the exact revision below. The script finds an existing Git worktree automatically. If the reference is missing, fetch it and prepare a detached checkout with the catalog prerequisites. On NixOS this includes the reference checkout's Android SDK link.

```bash
git fetch origin codex/intelligence-preview
git worktree add --detach ../wordperch-reference 0fc2f152278143116a1e92fa8a91528ee333a847
export WP_KOTLIN_REFERENCE="$PWD/../wordperch-reference"
```

From the repository root, run the following commands.

```bash
tools/dev/flutter-review check
tools/dev/flutter-review build
python3 -m http.server 19199 --bind 127.0.0.1 --directory apps/flutter/build/review
```

Open [the comparison](http://127.0.0.1:19199/) or [a TV example](http://127.0.0.1:19199/#display=tv&scene=ask&view=compare). Use `rebuild` after Dart edits to reuse the reference renders, or `assemble` for changes to the review shell alone. `prepare` fetches the locked packages for Flutter tooling. The synthetic assets and licenses live under `assets/`.

For private review, `tools/dev/flutter-review start` stages the assembled bundle and prints the Tailscale address. Use `status` or `stop` with the same command. The user service checks the peer's Tailscale identity and serves static files only. It requires a user-owned host and systemd. It does not access the reading server or any personal library. Never commit captures, private addresses, build output or keys.

## Verification

Install Python Playwright and its Chromium and WebKit browsers for the optional browser checks. Use a local review server. Save evidence outside the repository.

```bash
python3 tests/integration/flutter_comparison.py http://127.0.0.1:19199/ --output /tmp/review-chromium
python3 tests/integration/flutter_comparison.py http://127.0.0.1:19199/ --engine webkit --output /tmp/review-webkit
```

After building the release Playground, run `python3 tests/integration/flutter_editor.py` for unscripted editing checks in Chromium and WebKit. Each preset starts at a blank document. TV hands off to its private phone frame. The test taps the first paragraph, types, pastes two lines from a simulated clipboard, moves between paragraphs, undoes and redoes the paste and commits accented input. It exercises Chromium composition events and WebKit text insertion. It serves only local files through intercepted requests, uses no real clipboard data and saves no document. Physical keyboards, native input methods and assistive technology need separate testing.

Add `--scenes accounts connect approval` to either browser command for a focused check of provider artwork and TV focus as the display changes. Run `python3 tests/integration/test_flutter_review_host.py` to check the staged assets and MIME types without a browser.

- `lib/presets.dart` supplies all twelve frame sizes and `lib/catalog/stops.dart` adds the current review mappings to the app, tests and comparison host via `tool/manifest.dart`. The TV new-note step deliberately switches to the private phone frame. The other TV steps use 1920 × 1080.
- `lib/kit.dart` renders the cover, lighting, typography and controls. The `features/` subdirectories contain the individual feature models and views. Reader, Ask, settings, sample accounts, administration, study and the Notebook review tools live in separate modules. The Notebook uses AppFlowy Editor with local plugins for citations, note links, characters, evidence tables, questions and research views. The review host sends only named scene and motion commands. Sample writing stays in the Flutter session.
- `check` runs formatting, analysis and Flutter tests. These include the frame layouts, speed and play controls, multiline insertion, directional navigation, a source-to-note flow, simulated voice and private editing. Browser checks validate frame dimensions, reference decoding, app startup, request boundaries, a manual book transition and tour controls. Inspect the captures visually. A successful smoke test alone cannot establish parity.
- The reference word during playback can differ because the Kotlin renderer captured an advancing clock. The Flutter sample starts at a fixed word and continues running. The app launches paused outside an explicit playing example.
- The design sample has 69 books, six recordings and sample notes. The full library counts and remaining times are illustrative. Ask, voice, account and handoff controls use local examples. There is no microphone, inference, persistence or live sync. Drafts retain rich document snapshots in memory. A reload discards them. Detailed visual review, complete character exploration, cross-device continuity, accessibility qualification and native packages remain in the [next phases](../../docs/contributing/flutter-migration.md).
- WebKit in the desktop test environment returned black cover textures on the accelerated path. This review uses a CanvasKit CPU fallback for WebKit and local assets for both engines. Check scrolling, input latency, image rendering and heating on physical devices before adopting any production rendering configuration.
