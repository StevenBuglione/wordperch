# Flutter client verification

Follow [#252](https://github.com/StevenBuglione/wordperch/issues/252) for the current qualification status. The [interactive review](../../apps/flutter/README.md) uses synthetic data. The [deployment checks](https://github.com/StevenBuglione/wordperch/issues/253) remain separate from merging source changes. Verify signing identities, continuity and rollback before replacing an installed client.

## Connected screen review

[Issue #256](https://github.com/StevenBuglione/wordperch/issues/256) tracks the interactive layouts in the connected reader. Use the reader build for this review. The Playground still uses synthetic books and scripted responses. The two entry points share the display presets, tab faces, cover geometry, library spacing and AppFlowy document surface. Keep sample session objects and scripted actions out of the reader.

| Surface | What to try with a disposable account |
| --- | --- |
| Home and details | Open the centered cover for details. Check the chapter list and resume action against a saved position. Verify the fallback jacket on a book with no art. |
| Library and Search | Sort a filtered shelf, search, then go back. Check that the order and scroll position survive. Search from Home should return to Home. Series and Authors also have an optional tab setting. |
| Page, Focus and Listen | Reveal controls, switch modes, change speed, pause and reopen the book. Check X-Ray → Mentions against the reading boundary. On TV use the dedicated remote transport. |
| Ask | With Intelligence access, open a blank draft. Attach and remove a book with the plus and close controls. Switch tabs and open history without sending. Reload a saved thread and verify its chapter boundary. |
| Notebook | Open a note, hide and restore the list on a wide screen, edit and save, then reopen the source. On TV follow a highlight back to its page. |
| Account | Check the existing settings, administration and sign-out paths for each role. A restricted reader must have no Ask tab or X-Ray shortcut. |

An empty Ask draft does not attach the library. Only supported context can go into a request. Model, speech and voice availability still depends on the connected account, permissions, client and server. Do not use the Playground's simulated voice editor, generated media or scripted study results as evidence of a connected capability.

Run the Flutter checks and the disposable server checks below. The browser scenarios in `tests/integration/flutter_reader.py`, `flutter_chats.py`, `flutter_lookup.py` and `flutter_history.py` cover the main transitions. Use `flutter_pane.py`, `flutter_study.py`, `flutter_focus.py`, `flutter_listen.py` and `flutter_voice.py` for the in-book interactions. The voice tests use fixtures. They do not qualify a live provider.

## Development container

The development image in `deploy/Dockerfile` now packages the production Flutter reader. Build from the repository root. The test uses a random loopback port, a temporary database and volumes, the existing unprivileged service account and a read-only root filesystem. It requires Docker and Python Playwright with Chromium, WebKit and Firefox.

```sh
image_id=$(mktemp)
docker build -f deploy/Dockerfile --iidfile "$image_id" .
python3 tests/integration/flutter_container.py "$(cat "$image_id")"
```

The check verifies the files in the image, opens the owner setup page under `/private/reader/`, tests offline install assets and restarts the container with a synthetic owner. It removes its container and volumes and leaves the local image for inspection. The existing `tools/verify install` scenarios also check the Flutter loader and CanvasKit renderer. The [development install](../../deploy/README.md) remains separate from the household rollout.

## Disposable stock library

Build the Kotlin server with `tools/dev/gradlew :services:server:installDist` and the browser distribution with `tools/dev/flutter-reader`. Run the following from the repository root with Docker, Java 17 and Python Playwright available.

```sh
tools/verify household --flutter --subpath
tools/verify household --flutter --private-ca
tools/verify household --flutter --same-origin-replacement
python3 -I tests/integration/offhost_restore.py local --flutter
```

Despite its name, `tools/verify household` provisions a temporary stock Kavita and a disposable server. It never uses household settings. The first two cases open a private synthetic EPUB at a saved offset in Chromium and check the visible title, passage and reader controls. The private CA check needs OpenSSL. The replacement case checks that only the new library is active, and that a reader can explicitly restore the matching checkpoint without inheriting a different account’s access. Omit `--flutter` for the Kotlin reference only in a checkout with the original build module.

The local restore check uses the same recovery set as the second-host rehearsal, entirely in a temporary folder. It needs the pinned stock image already present and a Linux host able to run that image’s Kavita binary, including ICU and OpenSSL. It verifies the restored release files served over loopback, two independent readers, positions, originals, notes, bookmarks, session revocation, display reapproval, new writes and incomplete recovery sets. No device or deployed state is involved.

Build the packaged service and Open Library plugin with `./gradlew :services:server:installDist :plugins:open-library:jar`, then run `tools/dev/flutter-reader`. With Docker and Playwright available, run `python3 tests/integration/flutter_kavita.py`. This starts the existing sample stack on a free loopback port with a temporary home. It ignores private library settings, loads ten generated EPUBs into the pinned stock Kavita container and signs in to the Flutter reader from separate Chromium and WebKit browser sessions. Chromium turns a page and bookmarks it. WebKit must resume the same title at that bookmark and remove it. The sample container and state are removed on exit.

For a manual sample run, leave `WORDPERCH_DEV_KAVITA` unset and use `python3 -I tools/dev/stack.py --flutter`. The flag selects the verified production browser bundle. Missing, mixed or preview files stop startup. When that flag is omitted, only a checkout that includes the original Kotlin build module uses the old client. Removing the module also switches the desktop launchers to Flutter.

## Interface language

Settings → Personalize → Language applies the device default, English or Spanish immediately. The reader stores `ui.language` on the device and uses the existing account preference when restoring a session. A delayed response cannot replace a more recent choice. Debug builds also expose the pseudo-locale. Book content, titles, user writing and provider responses keep their original language.

Run `python3 tools/i18n/flutter_catalog.py` after changing the [shared interface catalogs](../../shared/i18n) or the Flutter-specific labels in `apps/flutter/l10n/reader.json`. The review check detects stale generated Dart. Some dynamic messages and status labels still need translation.

`tests/integration/flutter_language.py` exercises the release reader in Chromium and WebKit with a disposable server. The Android and Apple simulator checks also exercise native preference restoration.

## Settings

On phones, open the account card or choose a category from the grouped list. Tablets and web keep primary navigation above the category list and the active panel. On TV, move down the category list to preview a section, press Right or Select to enter and Left to return. The signed-in reader and paired display use their existing account permissions. Administration opens separately after the owner check.

Reading speed changes time estimates. The Focus pace, Listen speed and player progress switch keep their own device keys. Voice and Ask has the speech sample and Ask history preference. Notifications has quiet hours and alerts. Notes and export leads to Notebook and personal backups. Account contains sign-out and profile deletion. The library label follows the public showcase name and uses the existing `serverName` preference.

Run `flutter test test/reader_settings_test.dart` in `apps/flutter` for the twelve layout presets, speed isolation and TV focus. Use the release browser tests in `tests/integration` for sign-out, language, notifications, archives and credential boundaries.

Sign-in identifies the selected server. Settings → About compares the packaged build with the public release information for that same server. Phones, tablets and browsers can open the server’s release notes. The TV keeps its version and library name in the settings footer.

Both packaging scripts take the version from `gradle/wordperch-version.txt`. Set `WORDPERCH_BUILD_NUMBER` to the build being tested for both packaging and `tests/integration/flutter_version.py`. Without an override the web reader identifies a development build and the native preview uses build 201. The browser check uses a disposable library, simulates a newer build and checks that the release notes open on the original server.

## Mobile browser startup

Build with `tools/dev/flutter-reader`. This creates a release Wasm application and a JavaScript fallback with local renderers, icons and fonts. The pinned SDK supports deferred administration on JavaScript. The script enables Wasm deferred loading when the installed SDK advertises that option. The AppFlowy browser probe needs `package:web` for Wasm. Only the temporary build has this adapter. Check the upstream probe and remove the adapter once the pinned package supports Wasm directly.

The [Flutter loader](https://docs.flutter.dev/platform-integration/web/initialization) checks graphics and WasmGC support. The reader also gates WebKit on the exception instructions required by Dart and excludes Safari versions before 26.2. See [Flutter WebAssembly support](https://docs.flutter.dev/platform-integration/web/wasm). A manual retry selects CanvasKit for the tab without touching the account, saved books or reading position.

Enable worker rendering on the private HTTPS host. Scope isolation to the reader and its worker assets. In Caddy, place the following inside the authorized route before proxying, adjusting the public path if needed.

```caddyfile
header /preview/reader/* {
    Cross-Origin-Opener-Policy same-origin
    Cross-Origin-Embedder-Policy require-corp
}
```

Keep the reader, API and authenticated covers on the same origin. Check `crossOriginIsolated`, the loaded engine and the network transfer after reopening. A first frame precedes offline installation. The worker caches integrity-checked public assets for the selected renderer. When resource timing is unavailable it keeps both variants. Each online navigation checks the HTML release marker. Fixed script and module names revalidate with ETags. The server serves precompressed versions of large scripts, manifests, fonts and Wasm modules. Keep engine names revalidating across SDK changes.

Run `tests/integration/flutter_startup.py --engine webkit` to check compressed and uncompressed delivery. Use `tests/integration/flutter_shell_update.py` for upgrades and rollback. Check `tests/integration/flutter_history.py` on both targets since JavaScript history entries can become floating point numbers in Dart Wasm.

After `tools/dev/flutter-reader`, run `python3 -I tests/integration/browser_startup.py --flutter` with Playwright WebKit and repeat with `--chromium`. Set `CHROME_BIN` to the system Chromium executable when comparing with the original reader on a host without headless WebGL 2. Omit `--flutter` for that comparison.

The Flutter host uses the existing light, dark and contrast preferences while it loads. It respects reduced motion. The recovery dialog covers missing WebAssembly, a lost graphics context and failed downloads of the guard, bootstrap or main script. A slow load can complete while the reader waits. A failed load requires an explicit retry. The test checks accessible focus, saved storage and painted pixels at phone sizes. An unrelated error after startup must leave the active book alone.

## First use and reading modes

The browser, phones and tablets read `welcomed`, `mode`, `reader.way` and `reader.textScale` in the original device store. Setup offers Page, Focus and Listen, three appearances and four text sizes. Paired TV sessions skip first use. The same choices are available under Settings → Reading.

Opening a book normally prefers the reader’s previous mode for that book (`reader.mode.<reader>.<book>`). A passage link opens the page at the requested passage. Play remains explicit. Browser tests exercise resuming Focus and Listen, including a late speech event. The Android upgrade test checks that the original app can read the preferences after rollback.

## Library and Home

Home keeps the server’s featured book centered. Resume opens the last reading mode and Details opens the book. Continue reading and Recently added have their own cover rails. A saved shelf order wins over the default order. Search and the account menu sit above the cover on phones. Inbox is in the account menu. Turn on the mobile resume strip in Personalize if you want it in the library. Tablets and wider displays keep the tab bar at the top. On TV, Down from the selected Home tab goes to the primary reading action. Down from the selected Notebook tab reaches Highlights.

Settings → Personalize uses the existing device-local `appearance.v1` object. The navigation options control the initial tab, labels, order, Series and Authors, the mobile resume strip and the Ask shortcut. Reordering keeps hidden destinations in place. A change preserves unrelated player and Notebook fields. No part of this device preference belongs in a server update.

Run `python3 tests/integration/flutter_home.py --screens <new-local-directory>` after building both browser distributions. It captures both versions using identical synthetic input on eleven phone, tablet and web layouts. It requires Chromium with WebGL 2. Keep captures out of Git. Check the twelfth layout separately with the Android TV emulator, since an ordinary browser at TV resolution still displays the web reader.

Library uses a cover grid. Sort and Search remain visible. More filters opens reading status, counts, saved items, lists, shelves, series and authors as available. Series and Authors retain their search state across width changes. A book’s progress has its own accessibility node so the cover remains a button. The app requests display-sized decodes for covers and a smaller image for the ambient background. The request to Kavita still uses the existing authorized cover route. The public shell contains no book images.

Run `tests/integration/flutter_home.py --library --screens <new-directory>` to compare the two production grids with the same synthetic library. `test/reader_library_test.dart` exercises all 12 layouts, duplicate IDs, unavailable lists, sorting and search.

Library’s filters open Shelves and Lists. Use a book’s actions to change its membership. Collections and smart shelves use the reader’s server, while reading lists use the connected library. The client keeps opaque provider IDs intact. A shared TV can browse and arrange Up next. Personal devices manage collection contents, smart rules and sharing. Shared collections stay read-only for other readers.

Settings → Personalize → Home reads and writes the existing device key `home.rows`. A leading themed row follows the reading rows. A reader’s own rows follow Up next, or precede Recently added when Up next is hidden. Settings → Reading uses `reader.wpm` for times and smart shelf filtering. Focus speed and speech rate remain independent.

Run `python3 tests/integration/flutter_shelves.py` with the release browser build and packaged server for a round trip through smart shelf creation, filtering, editing and deletion. Flutter tests cover all display presets, ordering, paired restrictions and list request formats. The synthetic library does not establish write compatibility with a live Kavita account.

### Book details

Details keeps the cover centered and places the summary, author and available series on the same page. The title sits below the cover on a portrait phone and beside it on large screens. Choosing Notebook or Details on a phone collapses the header. The chapter rail opens at the current chapter and includes every numbered chapter. Front matter counts toward progress. Listen opens paused and leaves the saved mode unchanged. A paired TV shows a book guide when available. Borrowed books cannot be downloaded.

Run `tests/integration/flutter_home.py --details --screens <new-directory>` with both browser distributions for paired synthetic captures. The Flutter widget checks in `test/reader_book_test.dart` exercise all twelve layouts, including opening a passage from a note and saving its offset. The browser speech test checks the temporary Listen shortcut separately from changing the saved reading mode.

## Finishing a chapter or book

The last page exposes the existing completion and Look back controls. Only the server can credit a chapter. A seek never establishes coverage. Focus and Listen submit observed reading separately from the last saved position. Opening a chapter review requests the current reader’s moments from the server. Saving a moment retains its source and retries use the same note ID. Recap, Quiz and passage questions open a draft only when Intelligence is available.

`#/finished/<book>` reads an existing mark. Only explicit finish actions write it. Run `python3 tests/integration/flutter_finish.py` for the release browser checks, including a rating, read-only reload and a landscape review with the action footer still visible. The widget suite also exercises a rejected completion, a paired display and an account without Intelligence.

## Chats

Ask opens with an empty draft. A book in progress can appear as a suggestion. Selecting it adds the book and checkpoint to the draft. Catch me up and Who’s who prepare editable questions with that scope. Sending is a separate action. Removing the book keeps the draft. Chats groups saved conversations by pin and date. The phone model selector sits above the single-row composer. On a wide display it sits inside the composer. The paired display uses its remote and on-screen keyboard. Opening a reader link never submits a question.

In the reader, Ask opens a sheet below 840 logical pixels and docks on wider screens. The native tablet docks on the leading edge. The browser docks on the trailing edge. An existing `ask.pane` preference can reopen the floating layout. The book, chat and draft stay mounted as the reader resizes, minimizes and expands the conversation. TV offers Ask about this page in the reading controls and opens a full chat without selection.

The web selection footer exposes the same actions as the native text toolbar. Highlight uses the current UTF-16 range, capped at 4,000 complete code units. An overlapping saved annotation reopens in the editor. Ask waits for input, while Explain submits the existing fixed question after the normal account and terms checks. Only the first message carries the selection. Reader links, plain Ask and reopening a chat do not submit.

Run `tests/integration/flutter_pane.py` against the release reader for the draft and highlight round trip. It rejects any AI write. `test/reader_pane_test.dart` uses synthetic models to verify the Explain request body, the follow-up, keyboard insets and page state. The disposable Android upgrade check exercises the panel and system Back before the reading mode checks.

The per-session activity feed follows the existing newline-delimited task endpoint. A reconnect refreshes the list before reopening the stream, backing off from one second to 30 seconds. A signed-out or unsupported account stops the loop. The stream, partial answers and latest 50 completed tasks are discarded with the session. A thread opened during an answer merges saved turns with concurrent events by ID. Retries of interrupted sends use the same operation ID when the question, model and context are unchanged.

Run `tests/integration/flutter_chats.py` to pin, reopen, reload, observe a title changed from another session, unpin and remove one synthetic thread. The browser only permits PATCH and DELETE on that thread. `test/reader_feed_test.dart` uses synthetic events for answers, citations, task labels and reconnection. `test/reader_chats_test.dart` exercises the composer and existing message payloads at the 12 reference sizes with synthetic responses.

### Original Ask links

The book-specific `#/ask/<book>` route is separate from saved threads. Without an ID, use the featured book only if it has reading progress, then the first book in Continue Reading. Open the library when there is no reading context. A question supplied in a URL remains an unsent draft and is left out of the public history entry. This differs from the older automatic submission of arbitrary link text.

Each submitted book question gets its own operation ID. A manual retry keeps that ID. The next-question selection clears after submission. Stop discards late replies, but the server may still finish its work. The current Study surface handles recap and quiz shortcuts. The original answer can show the server’s sortable table, glossary, chapter timeline, chart, notes or quiz. Duplicate and remove affect this answer only. Personal pins keep their original per-server, reader and book key. Shared displays do not persist these views.

Run `tests/integration/flutter_book_ask.py` to exercise the book route and its original server response, pin storage and follow-ups in release browsers. `test/book_ask_test.dart` also covers all 12 display sizes, stopping a request, sorting, choice lifetime and existing pin data.

### System speech prompt and TV notes

The existing browser and Android one-shot speech prompt is independent of provider voice. Ask shows the mic with an empty field on supported devices. A successful transcript submits one question. A denial, cancellation or late event cannot send a second one. TV search accepts the same one-shot system input. A paired display can dictate a note, review it and choose Save note or Finish on my phone. Without recognition the handoff is still available. A retry reuses the original note ID.

`tests/integration/flutter_dictation.py` supplies synthetic browser recognition events and does not open a microphone. `test/tv_dictation_test.dart` exercises saving, retry, Back during delivery, cancelling, handoff and the unavailable state. Physical system recognizers and acoustic quality need device testing.

## Talk about this passage

The reader checks the existing server’s voice availability when an eligible reader opens Page mode. A paired TV, an offline book and a reader without Ask have no Talk action. Opening Talk connects to the same WordPerch origin. The opening frame contains the book ID, chapter link, visible UTF-16 offset and reply mode. The server resolves the passage. No provider credential crosses this socket.

Only Speak requests microphone access. A listening window expires after eight seconds, and waiting for an answer expires after twenty. The reader can type if microphone access is denied. Backgrounding interrupts the turn, and a lost connection needs an explicit reconnect. Leaving the sheet stops the audio and discards the transcript. Audio is in-memory mono PCM16 at 24 kHz.

Run `tests/integration/flutter_voice.py` against the isolated release build. The browser check uses an intercepted WordPerch socket and synthetic Web Audio input and output. The Flutter tests cover the state transitions, all display presets, and a loopback native WebSocket upgrade with synthetic cookies. These checks do not establish real hardware audio quality or qualify a provider.

### Isolated bookmark voice lab

The opt-in Kotlin voice lab has its own Flutter entry point in `lib/voice_lab_main.dart`. It replaces only the reader’s Intelligence panel inside the disposable loopback launcher. A paired display cannot use it. The media adapter still owns capture, WebRTC, playback and teardown. The Dart turn owns the one-use grant for the fixed sample, validates the anchor and reads the receipt before accepting a spoken confirmation. Checking an uncertain save cannot start another turn. Undo requires a separate tap after shutdown and never repeats on an uncertain response.

The regular reader build rejects the lab bridge. The lab omits the reader’s offline cache registration. The server accepts its Flutter marker only in the existing loopback voice trial. A bundle containing both markers fails validation.

With the existing Linux lab prerequisites, including JDK 17, the pinned Codex CLI, Chromium, Playwright and espeak-ng, run these from the repository root. If the system version has moved, `WORDPERCH_VOICE_CLI` can point at the reviewed Nix store executable. The digest and protocol checks still apply.

```bash
tools/dev/gradlew :services:server:distZip
tools/dev/flutter-reader
tools/dev/flutter-reader --voice-lab
python3 -I tools/dev/codex_voice_check.py
python3 -I tools/dev/codex_voice_suite.py --offline --flutter
```

The 13 offline cases use an empty account, a local media peer, synthetic speech and a disposable server. This verifies the UI and action contract. It cannot establish live recognition, account access, entitlement or cost. For private layout captures add an output directory to `python3 -I tools/dev/codex_voice_lab.py --flutter --offline`. Keep these outside Git. The separately packaged desktop voice launcher is an opt-in plan trial. Opening it is outside this offline procedure.

### Desktop practice launchers

`tools/dev/package-reader-preview --flutter` builds the isolated reader and confirmation window, prepares the existing JVM connector and writes four practice launchers under `apps/flutter/build/reader-preview`. They cover a highlight, a model choice, a second reader and a sample note. Both the launcher and the review window refuse live Flutter plan requests. Leave the Kotlin live qualification path in place.

Use `tests/integration/flutter_approval.py`, `flutter_note_review.py`, `flutter_companion.py` and `flutter_companion_review.py` with Chromium and WebKit. The last check uses a separate cookie and window to request the sample. It verifies that only the requester receives the answer and that a late approval after cancellation cannot release it.

## Activity and book privacy

The signed-in reader’s activity stream drives the badge in navigation or on phone Home and Chats. Preview tasks do not light it. Opening and dismissing Activity acknowledges finished work for this session. The panel offers only actions the task supports. A shared display uses its own cancellation route and cannot change private settings.

Book actions → Keep this book private blocks personal AI for that book. Restoring personal access requires confirmation. The switch checks the exact returned revision and decision. After a conflict or an interrupted save it reads the server again without repeating the write. A changed reader stops the flow.

Run `tests/integration/flutter_activity.py` with the release build. A synthetic refused task opens the book menu. Both browsers verify cancellation, confirmation and restoration. The widget tests exercise the twelve layouts, TV focus, Stop, revision mismatches and a changed reader.

## Provider accounts

Open Settings → Intelligence or connect from the chat model menu. The server supplies available providers and sign-in methods. A paired screen can request a phone link. Only the signed-in reader can redeem it, submit a code or disconnect an account. The browser removes the reference from the address before showing the confirmation. Closing a pending sign-in cancels its flow, including when the initial response arrives late.

Run `tests/integration/flutter_accounts.py` against the release build. It reads a real empty catalog from the temporary server, then uses a browser double for one-time handoff and cancellation. Service workers are blocked in this check so interception also covers repeat visits in WebKit. The offline suite runs with service workers enabled. `test/reader_accounts_test.dart` exercises connection methods and paired screen restrictions. These checks do not qualify any live provider.

### Local account controls

Before signing out, changing servers or reviewing profile deletion, the reader checks device accounts by slot. The entire status check has three seconds. Unchecked accounts stay visible. If the initial check finds nothing to review, the reader continues immediately. Opening an account limits the controls to disconnection and reminders. Returning from that detail always requires the reader to decide whether to continue, even after the last connection is gone.

Model capabilities distinguishes what the connection allows from the access granted to the reader. Opening the disclosure makes no model request. The web test `tests/integration/flutter_personal.py` checks cancellation, capabilities, model choice and removal with a simulated local account. `test/reader_departure_test.dart` exercises partial and stalled responses, Back, cancellation and removal across the handheld, tablet and web sizes.

When WordPerch Personal opens the reader, the top-level HTTP loopback tab consumes its one-use offer before routing to Intelligence. Only that tab holds the local access handle. Requests to the helper omit browser cookies and referrers and reject redirects. The tab shows device routes after server accounts and skips providers already in the roster or vault. Paired screens have no device account manager.

The three ChatGPT slots keep their own model preferences. Only the current menu’s opaque choices can be submitted. Switching slots discards the old list. Removing an OpenRouter key from a device leaves provider access unchanged. An unconfirmed revocation stays visible until the reader explicitly dismisses its warning.

Run `tests/integration/flutter_personal.py` against the release reader. The test intercepts the one-use ticket, account commands and model list under a temporary local origin. It exercises slot switching, model selection, clearing and warning acknowledgment and checks that a normal launch cannot reuse the link. No provider is contacted. The test does not qualify a live account.

The disposable desktop check also needs the connector's test classes and a separately built decision window. Start from an assembled Flutter reader and server distribution.

```sh
tools/dev/gradlew :apps:connector:testClasses :apps:connector:distZip :apps:connector:labClasses :apps:connector:installDist
tools/dev/flutter-approval
python3 tests/integration/flutter_personal_host.py
python3 tests/integration/flutter_approval.py
```

The first check runs the local Kotlin HTTP bridge with the provider-free account fixture. A top-level loopback launch allows the offered port for attachment and account commands. Only the reader-specific launch allows passage commands. The test covers cancellation by button and navigation, including rotation while waiting.

The second check pairs the Kotlin practice host with a fresh library. The reader can request a review but has no approval interface. The launcher verifies the fictional passage and model and shows them in a separate, network-denied browser context. That context has its own small Flutter build with no reader session, plugins or provider code. The test covers Enter, Escape, both explicit decisions, duplicate decisions, the returned answer and ending practice. These are synthetic checks. The shipped desktop launcher stays on Kotlin during comparison.

### Native personal confirmation on Linux

The comparison package uses the same connector and the same one-use passage contract as `apps/personal`. Build it with `tools/dev/package-personal-desktop --flutter --explain`. This creates a separate local launcher in `apps/connector/build/personal-flutter-explain`. The ordinary launcher still builds the original client. Packaging does not launch the server, enable passage requests or contact any provider.

The local connector runs one Flutter process per decision. It sends the model label, account number, passage and expiry through a private pipe. The window has no reader session or authorization endpoint. Only the exact one-use reply on successful exit before expiry permits the operation. Cancel has initial focus. When a long passage scrolls, the account and cost notice stay above the actions. At large text settings the notice can scroll independently.

Run the following after the release reader, server and connector builds above. Use a Linux host with Flutter desktop tooling, Java, Xvfb, xdotool and Openbox. The optional screenshot directory needs ImageMagick. The test opens a disposable virtual display and uses an in-memory fixture account.

```sh
tools/dev/gradlew :apps:connector:test :apps:connector:distZip
tools/dev/flutter-approval-linux
python3 tests/integration/flutter_passage_desktop.py
```

Check Escape, window close and expiry. Then Chromium and WebKit each exercise Enter to decline, Tab and Enter to allow, saving the explanation, revocation and reading the saved note after rollback. These fixtures cover the local window and synthetic session only. The installed desktop account stays outside the rehearsal.

### Saved highlights and one-use passage review

For a saved note, Explain → Meaning can offer the same paired choices as the Kotlin reader. The route fixes the payer and recipient. The reader rejects mismatched labels, a different quote or chapter, mixed catalogs, duplicated choices, a different operation, and any request to include the note body. It won’t silently switch to another provider. A personal passage gets a one-use binding only after an explicit choice, with a second check of the book’s privacy and revision. Its approval belongs to the local connector.

After the account and approval builds above, run `tests/integration/flutter_note_review.py` and `tests/integration/flutter_passage.py`. The first uses the practice reader and the fixed Notes sample. Save the explanation and follow a citation, then verify that both the source and answer return through read-only restore. The second uses a disposable local account and a simulated provider. It declines the first review, approves the second, saves the answer, revokes the session and checks the saved quote and receipt after disabling the trial. It opens Notebook by direct link on Chromium and through navigation on WebKit. These tests qualify no live accounts.

### Paired computer and practice sample

Settings → Intelligence offers the computer page only for a reader when the existing server enables connector pairing. The reader creates a short-lived code, checks the second code, then confirms or cancels. Linked computers report availability. Removing one requires confirmation. The optional one-time trial and the provider-free fixture have separate disclosures. The connector remains responsible for its own approval.

When the server offers practice, a second reader session or paired screen can request the fixed fictional sample. The request carries one operation ID. Only the session that paired the computer can review the code, choose a model and accept or decline. Only the requester receives the answer. Leaving cancels an unfinished practice request and never retries the submission. The paired display uses its own routes and cannot review an offer, list computers or pair one.

Build `:apps:connector:distZip :apps:connector:testClasses` with the other local test dependencies. Run `tests/integration/flutter_companion.py` against the Flutter reader release. It uses two browser contexts, the packaged loopback Kotlin broker and the test-only `ReaderFixture` with an isolated home. It uses no provider transport, credentials or private content. The Flutter companion and computer tests also cover cancellation, timeouts, mismatched operations, the 12 display layouts and delayed refresh during disconnect.

## Model selection and free models

The chat composer loads the signed-in reader’s catalog. Search matches all words across each account label, model name, identifier and description. The menu preserves the current model when a section collapses. The phone and web can edit favorites. A paired TV lands on the current model and can change the choice for that chat. A missing account or model requires an explicit new choice before sending.

The phone link at `/reader/?terms=openrouter` opens the disclosure. Only explicit acceptance writes the latest reader settings with the current revision. The TV observes that decision and stops polling on dismissal. Run `tests/integration/flutter_model_menu.py` against the local release build for cancellation, acceptance and reload. The Flutter tests use a synthetic catalog across all 12 sizes. These checks send no provider requests.

## Reading model preferences and spending

The default and Automatic stay on eligible server models. Personal accounts apply to specific reading tasks. By feature changes one override. Use for all changes the tasks the key is permitted to serve. A setting update carries the revision the reader saw. A failed write reloads the choices for review. The Explain guide uses only the same comparable test pack, thresholds and tie rules as Kotlin.

OpenRouter’s free terms and the approval for a metered key are separate. The settings sheet shows recipients, data handling and the payer before approval. Costs and limits remain integer millionths on the wire. OpenAI key accounts link to their external limits. A paired display gets no consent controls.

Run `tests/integration/flutter_spending.py` with the release build. Only the synthetic account list is substituted. The temporary server receives the free-only preference and handles consent, changing a limit and withdrawing. No key or model request is involved. The test checks that the switch and consent row have disjoint accessibility bounds. `test/reader_spending_test.dart` covers the twelve reference sizes, model eligibility, conflicting writes, custom limits and unmetered providers.

## Usage and receipts

For a generated recap or explanation, About this answer pauses narration and opens that operation’s receipt. The action is hidden for sources alone, paired displays and TV. The receipt shows a substituted model when reported. Checking, marking and undoing use only the signed-in reader’s usage route. Back returns to the same paragraph.

Run `tests/integration/flutter_receipt.py` for a synthetic cached answer in both release browsers, `flutter_study.py` for the source-only path and `flutter_usage.py` for receipt changes on the Kotlin server.

Settings → Intelligence → Recent activity reads the signed-in reader’s own requests. Activity keeps the result separate from the charge. The server can recheck a provider receipt. The client never resubmits the original question. A reader can record that an unknown request was not charged and undo the mark. Neither action changes a provider’s bill.

`tests/integration/flutter_usage.py` inserts one synthetic unconfirmed receipt in the temporary database. Both browser engines verify a read followed by just two writes for marking and undoing. `test/reader_usage_test.dart` checks the reference sizes, amount formatting, comparison links, five-second refresh for active requests and exclusion on paired displays.

## Study shortcuts and Notebook

Home reads the current book’s quiz progress without requesting an answer. A reader who taps a Catch up question opens a conversation with that book and the fixed question. The same account and model checks apply as in Chats. Saved recaps and explanations resolve from Notebook by book, note and revision. A changed or removed entry cannot silently open a different revision. See `test/catch_up_test.dart` for the twelve sizes.

The Notebook and passage editor bind the server’s existing Entry forms to Note, Reflection and Flashcard. Unknown fields, duplicate fields and partial forms fall back to Kotlin’s default fields. Switching from a note uses the first paragraph for the question or idea. The remaining text becomes the answer or reason. Switching back joins them with a blank line. Saved explanations and recaps retain their marker unless the reader turns it off. The tag options come from the notebook or the open book. Mentions use only the people in that reader’s book-scoped X-Ray response.

The production editor stores plain text. Its AppFlowy keyboard commands preserve literal Markdown, paragraph breaks and inline tags. The Playground keeps rich formatting. When screen reader semantics are active the production editor uses native multiline fields. Run the Flutter tests in `annotation_input_test.dart` and `study_forms_test.dart` for composition, paste, format conversion, suggestions and save/reopen. The browser checks in `tests/integration/flutter_reader.py` and `tests/integration/flutter_notebook.py` exercise field selection, form switching and server writes.

Notebook keeps the AppFlowy draft mounted when switching to Practice or Explain. Practice uses the saved entry locally. Explain sends the saved note identifier to the Kotlin server. The paired display uses the display routes. Study narration requests a device voice and never advances reading progress.

`data/study.dart` prepares one operation per action. A stream can reattach to the same running or completed operation once. Only an absent prepare route can select the older protocol. Restore, resume-only and comparisons cannot take that fallback. The ordinary automatic path accepts only a verified local model or sources. The comparison path checks the first answer, exact passages, recipient, billing and any required confirmation. The server checks the edition and reading boundaries. The client checks the snapshot structure, citations, text and quiz answers before presenting results.

Reading a citation leaves a one-hop return in memory. The client reloads the exact prepared operation using its identifiers before presenting the answer, evidence, paused narration or graded question again. Only a temporary upstream, reader or storage outage offers another restore. A failed restore never prepares another answer.

Run `tests/integration/flutter_study.py` after building the release reader. It opens a saved synthetic flashcard, types a draft, practices, explains, returns from citations in the explanation and graded quiz, then verifies both restore payloads and the unsaved draft. `tests/integration/flutter_contract.py` checks source-only explanation, recap and restoration, plus quiz grading through the paired API. The 12-size widget checks in `test/study_interaction_test.dart` also mount the scoped recap directly. They do not establish production entry-point parity, physical TV navigation, installed speech support or live provider behavior.

Run `tests/integration/flutter_citation.py` and `tests/integration/flutter_evidence.py` with the same release build, a packaged server, Chromium and WebKit. Both scripts use isolated synthetic libraries. The first opens saved answers on a second device and checks that the existing checkpoint, notes and study state survive. The second checks that returning from Timeline and People restores the passage, keyboard focus and paused word through window rotation. It uses a silent speech fixture and refuses a network-only voice. Opening a passage by itself must leave progress unchanged. A subsequent reading action still saves normally.

### Earlier servers

An existing saved Notebook passage can still use the original book explanation when both Study routes are absent. A prepared request, partial response, denial, timeout or restore failure cannot take that path. The app sends the fixed question and note ID. The draft stays in the editor.

The answer accepts only Kotlin’s closed set of component names and evidence layouts. Unknown arrangements fall back to summary and sources. TV sessions read through the display route and cannot save an answer. On a personal device, a repeated save for the same book, passage and text reuses the same annotation ID for the lifetime of the reader session.

Run `tests/integration/flutter_book_answer.py` with the release reader to exercise the original answer handler and return to an unsaved draft. `tests/integration/flutter_study.py` checks the current server path.

## Suggested changes

On a reader's device, a nonempty Notebook shows the server's suggested changes above the note list when there are any. The paired TV never requests this feed. Merge previews compare the originals vertically on a phone and side by side on a larger screen. A tag shows both versions. A filing change shows the source passage and destination chapter. These existing server suggestions are independent of the on-device tools for a selection of notes. They require no AI provider.

Accept and Accept all submit only the reviewed IDs. A failed request keeps its operation ID for a retry of the same set. Stale notes refresh the list for another review. Skipping dismisses a suggestion without revising any notes. Newly suggested merges require their own review, even when a batch just combined notes on the same passage.

Run `tests/integration/note_suggestions.py --flutter` with the release reader, packaged server and Playwright. The same check without the flag uses the Kotlin reference. Both verify the painted merge preview and Skip on phones and tablets in Chromium and WebKit. `tests/integration/flutter_suggestion_retry.py` discards a successful batch response and checks the second response, revisions, subsequent proposal, saved flashcard and provider usage.

## Notebook highlights

The Notes and Highlights switch selects the reader’s notebook or the server’s paged list of highlighted passages. The server filters by query, book, tag and time. Markdown and CSV export use the same filter and reader session. On a paired screen the client only calls display routes. A TV citation is private to the open page and must match the book, resource, UTF-16 offset and text. A changed passage is never matched by guessing a nearby offset.

Run `tests/integration/flutter_highlights.py` for both browser engines, and the disposable TV check below for D-pad selection, passage opening and Back. The native share sheets require device interaction.

## Device notifications

Alerts on this device is separate from the account’s choices for new books, X-Ray guides and administrator replies. Changing the route alone never opens a permission prompt. The reader asks on the switch gesture, observes the previous device ID and last notification time, and registers only for routes that reach this device. Opening a book holds alerts unless the reader chose otherwise. Outside quiet hours, the latest three fresh items may alert. A paired TV never registers.

The browser keeps the earlier worker’s Inbox target. Sign-out removes the server registration and browser subscription before clearing the session. A browser that never received permission skips subscription lookup. The local worker and offline shell stay under the existing reader origin.

Android restores the existing alarm identities, UnifiedPush keys and registration. The periodic job remains available without a distributor. iOS uses local reminders, background fetch and the existing conditional relay. The OS decides when to wake the client. Neither host requests notification permission during a wake. The background engine reads the protected session and checks the Inbox through the same Kotlin API. A pending legacy sign-out or re-import prevents that check. The foreground reader rereads the delivery cutoff before showing news. Sign-out cancels the local schedule and background work.

The Android upgrade rehearsal inserts a new book into the disposable Inbox after sending the app to the background. It forces job 4701, checks the news notification and opens the Inbox. The iOS test injects a local silent notification into each simulator and waits for a new authenticated request. These rehearsals cannot establish delivery through a real distributor or APNs.

Run `tests/integration/flutter_alerts.py` against the browser release. The OS notification, subscription and delivery endpoints are synthetic. Account preferences use the disposable Kotlin server. Run `test/reader_alerts_test.dart` from the Flutter suite for local days, reminder timing, permission refusal and sign-out during registration. Real push delivery requires separate device verification.

## Connected accounts

Settings → Connected accounts shows Kavita status for the active reader. The vault returns metadata. It never fills the password field. The server decides which slots accept a replacement and verifies Kavita account identity. Library removal requires confirmation and signs the reader out on all devices. Paired displays have a separate read-only endpoint.

An Intelligence credential can outlive its provider’s availability. Only credentials missing from both the provider list and its credential references appear separately. These entries support removal in personal settings. They never offer manual sign-in, key replacement or model selection. An older server without the vault route still shows its offered accounts.

Run `tests/integration/flutter_vault.py` only with its disposable fixture. Both browser engines cancel and replace a synthetic key, cancel removal, then remove the fixture connection and check a second session was revoked. The mock tests in `test/reader_vault_test.dart` cover all twelve display sizes, account mismatch, unoffered credentials and display restrictions.

## Library and server connections

Settings → Library and server groups linked libraries, OPDS passwords, reader-approved plugins, automations, personal MCP tokens and scoped API keys. The personal controls stay off TV. Readers without the Intelligence permission also lose both entrances to MCP tokens. These connect other apps to the reader’s library. They do not sign the reader into a personal AI provider.

The server supplies available libraries, plugins, destinations and event kinds. One-time credentials appear in a dismissible dialog, outside the saved list and navigation state. Script access starts at library read for 90 days. Agents start read-only. An explicit action can allow notes and bookmarks. The owner’s administrative keys stay on the separate administration surface.

Run `tests/integration/flutter_grants.py` for creation, change, refresh and revocation on fresh accounts in both release browsers. `tests/integration/flutter_automations.py` owns a temporary export directory, pauses a Markdown automation, posts a synthetic note, resumes it and checks both the file and the delivery receipt before deleting the automation. Flutter tests cover the other target forms, retry, plugin permission text and controls with doubles. Neither check sends to a real external receiver.

## Plugin views

Kotlin’s plugin host still owns the approved code and all actions. Flutter renders the server’s view catalog on TV Home, on book details, under Library and server and in the chapter picker. It hides unknown nodes, omits external links on TV, and restores switches and choices if a write is refused. The paired client uses the server’s shared plugin-view routes, which accept a display session. No plugin is installed in the app.

Build the permissionless fixture with `tools/dev/gradlew :plugins:testing:view-lab:jar` and run `tests/integration/flutter_plugins.py` against the assembled release. It installs and approves the fixture on a disposable server only. It checks the reader slot, an unprivileged title, a settings counter after reload and the absence of rejected and owner-only entries. The Flutter tests exercise the remaining catalog shapes, nested endpoint paths, the TV remote and failed writes.

## Taking your data with you

The reader can export a ZIP, a Markdown folder or the existing JSON archive from Settings and Notebook. A notebook filtered to one unambiguous book can export just that book. The import picker passes the original ZIP or JSON bytes to the server, which owns duplicate detection and passage matching. The browser uses an explicit download link to keep WebKit from displaying the JSON in place of the reader. Paired screens cannot import, export, forget a book or delete an account.

`tests/integration/flutter_archive.py` uses a fresh server and synthetic reader. It checks all three formats, a malformed input, a ZIP restore after forgetting the book, two repeat imports, cancellation and deletion of the test profile. A second session must lose access. Never point the fixture at a reading installation. Native chooser checks and the separate personal-provider departure flow still need qualification.

## Lending and original files

Book actions uses the server’s loan state and household list. The borrower can renew once or give the book back. The lender can recall each loan. A paired display has no loan actions. The book page shows the owner and due date. Original files open with a short-lived single-use link. The client validates the route and reconstructs the address on the current server. Both manual and automatic offline downloads recheck the book’s detail because shelf summaries can omit the loan.

Run `tests/integration/flutter_loans.py` with the browser test environment. It uses two disposable accounts with disjoint libraries and a synthetic cover. A missing cover is a known Kotlin server edge case. With this fixture serving JSON instead of an image, calling the cover endpoint on a borrowed book ended the loan as though the lender had lost access. This reproduces with the API alone. The Flutter port leaves the server unchanged.

## Reader fonts

Settings → Reading → Your fonts manages the signed-in reader’s typefaces. The book’s Display menu applies the same family to that book. Flutter resolves the existing family and file IDs after a rename and uses Newsreader when the selected face is gone. Paired displays can read the linked account’s fonts, with no upload or local retention. Personal devices verify the byte count and digest before using a server or saved face.

Run `tests/integration/flutter_fonts.py` against the browser build with the same environment as `flutter_reader.py`. It uses the bundled Inter test input on an isolated server to exercise upload, selection, rename, reload and removal. The native file choosers still require hands-on checks.

## Browser navigation

The release entry point uses the existing `#/…` addresses. `data/location.dart` parses Kotlin links, `reader/navigation.dart` keeps browser history aligned with Navigator, and `reader/workspace_links.dart` looks up books and notes as the signed-in reader. Reader links, book details, search, authors, series, Notebook, drafts, note history, chats and device settings have destinations. Some parsed addresses still need their corresponding screens, including remote control, export and chapter debrief.

Run `python3 tests/integration/flutter_history.py` against the release bundle. It covers a returned sign-in error, a book link through sign-in, closing a reader panel with Back, moving backward and forward between pages, opening Notebook while a checkpoint is being saved, restoring it after reload and handling the original query-string form of search. Provider link and unlink use a synthetic response in `test/browser_navigation_test.dart`. The release check never contacts an identity provider.

## Setup and pairing

Native clients start at **Connect to your server**. Type a hostname or a complete HTTPS address. Only manual entry fills in an omitted HTTPS scheme. Stored addresses still require explicit transport validation. Phones and tablets focus the field on entry. On a TV press Down to focus it, then Select to edit. A fresh, credential-free client checks the server status and capabilities before creating any reader or display connection. New or unconfigured installations show the existing browser setup address and QR code. Check again keeps the same address until setup is complete. A manual connection resets the last reader marker without moving pending work to a new account.

Run `flutter test test/server_step_test.dart test/installation_test.dart` for the field and keyboard, unavailable setup, device layout, QR destination, public request boundaries and installation validation. The native step uses all twelve review dimensions for layout tests. The in-browser product keeps its own same-origin entry point.

Open `/reader/#/setup` in a browser. The first-run flow uses the server’s existing five setup steps. Skipped steps remain available from administration. Reloading retains the step and drops the temporary Kavita key. A reader on a phone or TV with an unconfigured server gets the browser setup address. The sign-in wall fetches only public numbered showcase slots.

A TV requests its own code and keeps the exchange proof on the device. Scanning opens the browser on the same server and preserves the pending code for up to ten minutes across sign-in. The reader has to review and approve the TV by name. Replacing a code cancels the previous offer.

Use `python3 tests/integration/flutter_setup.py` and `python3 tests/integration/flutter_pair.py` after building the release web bundle and server. Both run on loopback in Chromium and WebKit with disposable data. The second test exercises a QR link directly. It does not measure camera readability.

### TV remote

The paired Flutter display uses the existing `display/now` route. It reports changes at most four times a second, refreshes an unchanged reading state every two seconds and refreshes Home every ten seconds. The Kotlin server supplies the passage, checks the reader’s access and consumes pending commands. The display sends the anchor, never its own passage text. Page mode saves after a settled turn, and playback saves every ten seconds. A 30-second comparison offers the position on a later chapter or more than 400 UTF-16 units ahead.

Home shows an active TV. Open Remote from Devices or a live TV, or use Read on in a book’s actions. The remote follows the passage, turns pages, controls Focus and Listen, opens Ask with the book, saves an anchored note or opens the same book locally. A draft retains the passage on which it started even if playback advances. The TV never uses a reader-only endpoint.

`flutter_pair.py` checks the phone controls against a disposable display session. `flutter_native.py tv` verifies the other end with a disposable Android TV emulator, including an open command and both page directions.

## Browser administration

`reader/owner_page.dart` checks access before presenting the owner navigation. Its eleven destinations use the existing v2 routes. The server decides which operations the account may perform. Native readers and paired displays never ask for an owner session. A reader who is also signed in as owner can use the reader’s existing preparation permissions. Provider questions, operator-only controls and environment overrides come from the Kotlin settings flow. Personal providers stay disabled for qualification.

Run `python3 tests/integration/flutter_owner.py` after building the release web bundle and packaged server. It uses a temporary owner and synthetic reader on loopback, changes one download permission, freezes the temporary Home layout, verifies a storage limit and opens invitation sign-in in a separate guest context. Other administration writes, including plugin approval and preparation requests, use test doubles. Do not use a household session for these tests.

## Listen

The reader starts paused. Speech follows the current chapter in short ranges, using the existing voice and rate preferences. Android and Apple clients use platform channels to their system synthesizers. The browser uses Web Speech. Word events only advance the checkpoint for the active utterance. Canceled speech cannot advance the position.

On TV, Listen shares the Page and Focus controls. It centers the current sentence and keeps the current word highlighted when follow is enabled. While playing, the bar hides after 4.5 seconds of inactivity on the transport. Accessibility detail, a menu or the timeline keeps it visible. Up or Down restores the controls. Left and Right step one sentence during uninterrupted playback. The timeline previews ten seconds at the chosen rate. Select confirms the word and Back discards it. More opens voice, speed and sleep options. The TV emulator check uses the D-pad without starting device speech. The widget checks use synthetic speech events.

Run `python3 tests/integration/flutter_listen.py` against the release browser bundle. It replaces the speech engine with deterministic callbacks, pauses, injects a late event and checks the saved UTF-16 offset against the Kotlin server. The Android upgrade check opens voice selection and preserves Listen speed across a rollback. Neither proves that speech is audible. Verify playback, interruptions and voice availability on real hardware before cutover.

## Ebook layout

In Page mode the title and chapter stay above the text. Tap the page or use the reading-mode target on the chapter track for the shared controls. The outside 22% of each side turns a paged spread. The mode switch follows Kotlin’s Focus, Listen, Page order. Drag the timeline to seek within this chapter. Tap it to check progress. More includes Find, the current bookmark and X-Ray when available. The regular library route can also open the book or Notebook after saving. A conflict or interrupted save keeps the existing choice of how to leave.

Use `python3 tests/integration/flutter_home.py --reader --screens <new-directory>` with the Flutter reader built. The test builds the historical distribution. Compare reading and controls at each phone, tablet and desktop size. The check inspects mode order and position, the lower actions and dismissal. Use the separate display session for TV. `flutter_pane.py` substitutes a clipboard in the fixture page, verifies the selected word, then exercises the in-book conversation and a highlight. `flutter_markup.py` checks the footnote button separately from the passage and the progress indicator.

In Focus on phone, tablet and web, the mode switch and centered playback controls appear around a fixed recognition point. Tap the word or press Space to play or pause. Left and Right move by sentence within a chapter. The chapter track previews a word before seeking. Tap the speed to cycle through allowed values, drag it vertically to preview and release to commit, or swipe on the right edge to change speed during playback. Display controls the typeface, group size and theme. More controls speed, read-aloud and punctuation pauses. Speech uses the existing device speaker only during playback. Android touch exploration presents sentences.

Run `python3 tests/integration/flutter_home.py --focus --screens <new-directory>` to capture the two release clients at eleven browser sizes, including playing samples and the two named sliders. The TV has a separate remote layout. `focus_playback_test.dart` covers the source offsets of split words, timing, sentence limits, interrupted speech and reflow. `focus_controls_test.dart` covers drag cancellation, nested menus, shortcuts and chapter preview. Browser screenshots do not establish hardware or screen-reader parity.

On a paired TV the Page view keeps the title, chapter and a short hint above the reading surface. Left and Right move 85% of the viewport. The phone’s page commands use the same movement. Further forward at the end opens the chapter step. Back dismisses it without completing the chapter. Down or Select reveals the shared bar with Contents focused. A reader without Intelligence sees neither Ask nor X-Ray. Up selects the chapter rail and Up again reaches Display. More holds bookmarks, the note handoff and the route back to book details when available. Reader plugins load independently for the open chapter and appear below those actions. TV search for mentions starts in X-Ray. Opening the bar keeps the text in place and suspends page commands.

On Android TV, Focus opens paused on Play. Down during playback restores controls. Down again selects the chapter rail and briefly shows the chapter and book progress. Left or Right previews a 2.5% step. Select commits and Back cancels without moving the saved position. Down from the rail reaches Focus, Listen and Page. The remote can open More and Display, change speed and return to the previous control. During playback, the fixed word and bottom progress line remain. A changed speed appears for 1.5 seconds.

Run `python3 tests/integration/flutter_native.py tv` under the TV emulator lock with the emulator APK. The test follows the remote from Page into Focus and back. It checks paired server state, the slider’s reported percentage before, during and after cancellation, the options menu and return to Page. Synthetic captures stay under the ignored native build directory.

When Focus reaches the end of a numbered chapter with another section ahead, Continue or ten seconds on the countdown opens the next section. Pause, Back, Look back and app interruption cancel the countdown. Only the server decides whether a chapter is complete. `tests/integration/flutter_focus.py` uses a temporary copy of the fixture book with numbered chapters to exercise this in Chromium and WebKit. The widget tests cover the countdown and interruptions on all twelve presets.

The reader uses the existing `reader.layout` and `reader.columns` preferences and their book overrides. Scroll is the default. Pages uses a single column below 980 logical pixels and can show two at or above that threshold, separated by 64 logical pixels. The paired TV keeps remote-driven pages. Layout changes remeasure text without rewriting the UTF-16 position. Scrolling stops at the end of the chapter.

Run `python3 tests/integration/flutter_layout.py` against the isolated release build. It drives the mouse wheel, switches to Pages, rotates the viewport, selects one column and returns to Scroll in Chromium and WebKit. The widget tests exercise all twelve presets and check the exact offsets on either side of the breakpoint. Browser rotation is a resize check. Physical gestures, large-book performance and assistive technologies still need device testing.

`python3 tests/integration/flutter_markup.py` opens the checked-in EPUB, Kobo EPUB, FB2 and zipped FB2 fixtures. It follows footnotes and checks the illustrations served with the edition. The same source spans drive Flutter text measurement and selection. Footnote markers, emphasis, headings, chapter openings and saved highlights retain their original UTF-16 positions. Image requests stay on the reader or paired-display route for the current edition. The Kindle fixtures contain headers only and are not readable books.

## Finding a passage and X-Ray

Run `python3 tests/integration/flutter_lookup.py` with the release browser build. The synthetic book repeats two names so the Kotlin index has enough mentions. The test checks that saving one person creates the original `#xray` annotation, then follows a search result and compares the new server checkpoint with the annotation anchor. The phone check also selects a word, reads a definition from the temporary dictionary and verifies the original offsets and `#word` note. The translation probe expects a missing-account response. No provider is needed.

`data/reader_lookup.dart` obtains reading reach before looking for text. Both matches and snippets stop at that limit. The paired display reads sections using its own session, without reader-manifest access. A checkpoint alone never extends confirmed reach. The separate catch-up action appears only if the server offers it. Opening a person never generates a description or sends a chat message. The explicit Describe action requires the server's offer. A stopped or superseded request cannot replace the active selection.

## Original pages and comics

Run `python3 tests/integration/flutter_pages.py` after the web and server builds. It serves the checked-in text PDF, scan, CBZ, CBR and CB7 through the same disposable server used for EPUB. The checks include selecting a title, verifying its stored quote and offsets, changing views partway through a chapter, restoring a saved place and revisiting a bookmark after a reload.

The server supplies page images, word boxes, series information and the mapping between printed pages and canonical text. Flutter uses zero-based page indexes internally. The HTTP page numbers start at one. Scans keep the page in progress and encode bookmark depth separately in ten-thousandths. Comic spreads keep the cover and wide artwork alone, and change visual order without changing checkpoint order. The local display settings use the existing per-series and per-book keys.

## Who owns each decision

| Boundary | Responsibility |
| --- | --- |
| Kotlin server | Authorization, SQLite migrations, accounts, Kavita access, canonical text and manifests, confirmed reading reach, revision checks and provider qualification |
| Dart domain | UTF-16 offsets, complete-character boundaries, reattaching places on an edition change, streaks, series gaps and shelf rules, tested against shared examples |
| Dart data | Scoped HTTP transport, conditional writes, catalog, content integrity, notes and progress. All paths and verbs derive from the checked-in v2 contract. A generated operation does not imply a complete feature. |
| Browser | Same-origin requests and HttpOnly session storage |
| Native | Origin-bound cookie store with an injected vault. The integration probe uses ephemeral memory. The native host uses flutter_secure_storage. Test transfer separately from a fresh sign-in. |
| Editor | AppFlowy Editor with WordPerch block builders. An annotation’s quoted passage, offsets, revision and text remain separate from structured Notebook documents. |

The client checks edition identity, contiguous block boundaries and the digest of each block before using the text. Saving a location and acknowledging what someone read are separate operations. A stale revision returns the other location to the caller. A retry of an uncertain save uses the original key. A reading writer acknowledges forward batches with an epoch, increasing sequence and operation UUID.

## Verify locally

For browser and Android comparisons, [the reference builder](../../tests/integration/flutter_shipping.py) extracts the shipping UI from [db864662](https://github.com/StevenBuglione/wordperch/commit/db864662113a2885e69f3836181da25b6b8e7a00) into a temporary directory. Keep that commit reachable locally. A shallow clone missing it must fetch history before running a comparison. These tests build with the archived Gradle wrapper, a disposable Android home and no build cache. They do not accept previously built Kotlin packages from the checkout. Ordinary Flutter checks only need the current Flutter reader and Kotlin server.

Use the pinned Flutter SDK from `tools/dev/flutter-review` on PATH, with a JDK for the server probe. From the repository root run

```sh
tools/dev/flutter-review check
./tools/verify fixture-parity
tools/dev/gradlew :services:server:distZip
tools/dev/flutter-reader
python3 tests/integration/flutter_contract.py
```

The probe launches an isolated server with a temporary database, synthetic upstream and generated multi-block book. It checks sign-in and restart, catalog, chapter verification, idempotent writes, stale progress, reading evidence, note revisions and logout. It requires no household configuration or external service account.

The API client in `apps/flutter/lib/data/api/` (operations, the paired-display mapping, models and typed calls) is generated from the contract, which is generated from the Rust wire types. After an intentional API change, run `tools/dev/cargo xtask contract` and then `tools/dev/cargo xtask dart`. `tools/dev/rust-gate` checks both byte for byte. See [Rust development](rust.md#the-contract-and-the-dart-client). Keep adapters small and test actual responses through the server, including errors and empty replies.

## Run the reader on a disposable server

With Playwright, Chromium and WebKit installed, run the following commands after the server build above.

```sh
tools/dev/flutter-reader
python3 tests/integration/flutter_reader.py
python3 tests/integration/flutter_queues.py
python3 tests/integration/flutter_saved.py
```

The reader uses the same origin and server path prefix as its web host. The build stages a separate web shell, excludes the sample jackets and never copies the comparison controls or Kotlin renders. The server checks the reader marker and the local CanvasKit distribution before startup. Existing installations can still use the Kotlin distribution during qualification.

The browser test signs into the same synthetic account twice. It opens a generated book in page mode, switches to paused focus, plays, saves and resolves a stale checkpoint. One browser marks a page and the other opens and removes the bookmark. Both reload the saved place with independent Focus speeds. The browser accessibility test edits a flashcard answer, verifies the second browser receives the change with the original question, then signs out. It rejects external requests and AI mutations. The UI tests cover all comparison sizes. A simulated viewport does not test a physical remote, keyboard, microphone or native auth callback.

### Browser installation identity

Both web builds consume the unchanged [install manifest and launcher icons](../../design/brand/web). Keep the relative ID, scope and launch URL so installations under a server prefix reopen at the reader. Only the six approved PNGs and manifest enter the offline icon list. The isolated voice lab omits the install manifest.

Run `node --test tests/integration/app_assets.test.mjs` and `python3 tests/integration/flutter_install.py` after building the reader and disposable server. Chromium, WebKit and Firefox check the relative launch identity, image sizes, exact served files and offline response bytes. A physical Home Screen install remains a separate device check.

### Browser startup and rollback

Build the Flutter reader and run `python3 tests/integration/flutter_startup.py --compare` to measure the signed-in Home control, the click into Page and resource transfer in fresh and reused browser contexts. The service worker is disabled for these samples to isolate the HTTP cache. Use `--engine firefox` or `--engine webkit` without `--compare` for the Flutter startup path. These loopback timings include browser automation overhead. They do not measure device frame times.

On Linux, `python3 tests/integration/flutter_motion.py --sizes phone tablet web --runs 3` also compares scrolling through 61 synthetic titles, opening Details and Page, starting and pausing Focus, opening the editor, typing, resizing and saving. The test checks the submitted note after resizing. It builds Kotlin from the pinned shipping Git revision and alternates which reader goes first. Use a checkout with that revision available, JDK 17, Chromium and Playwright.

The table shows medians of three pairs in Chromium 156 on Linux with software graphics, on a shared build machine. Each cell gives Kotlin then Flutter. Home measures time until the signed-in Start control appears. Page starts at the click. Transfer counts use the browser resource timing API with service workers blocked. Memory is the largest observed single renderer RSS high-water mark across the interaction sequence.

| Viewport | Cold Home (ms) | Cold Page (ms) | Warm Home (ms) | Warm transfer (bytes) | Renderer (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 402 × 874 | 3,667 / 1,623 | 910 / 473 | 2,240 / 1,527 | 25,660 / 25,986 | 355 / 313 |
| 1,194 × 834 | 1,933 / 1,677 | 1,009 / 505 | 1,983 / 1,564 | 27,300 / 26,970 | 374 / 352 |
| 1,440 × 900 | 2,036 / 1,660 | 951 / 542 | 1,930 / 1,573 | 27,956 / 27,626 | 366 / 375 |

A desktop pilot before revalidation reported 4,017,395 warm bytes for Flutter. WebKit and Firefox passed the conditional HTTP checks but reported substantially more warm transfer than Chromium. The script also reports browser animation callback intervals. At desktop size the median of the run-level 95th percentiles during scrolling was 33 ms for Kotlin and 50 ms for Flutter. Both measured about 17 ms during Focus and typing. The results include automation and scheduling delays. They cannot establish how many frames reached a device display.

Use an isolated home for the browser release rehearsal. The test creates one automatically. It needs a JDK, Chromium and Playwright WebKit in the same test environment as `flutter_reader.py`.

```sh
tools/dev/gradlew :services:server:installDist :services:server:distZip
tools/dev/flutter-reader
python3 -m unittest discover -s tests/integration -p test_household.py
python3 tests/integration/flutter_shell_update.py
```

The rehearsal uses the real staging functions and an APK placeholder. It stages the Kotlin package and two Flutter web patches, then switches the temporary `current` link on a loopback server. Chromium and WebKit each start with Kotlin and keep one signed-in profile through Flutter installation, cached launches, an update with a changed script, both rollbacks and a return to Flutter. The test checks the bytes served after each switch. The production build selector remains on Kotlin during qualification.

The Flutter verifier derives allowed paths from the bundle, checks the entry page and worker against the same release digest and verifies each compressed representation. It refuses preview markers and mixed clients. The disposable household tests cover corrupt packages, unchanged server and device files, the snapshot reference and the original rollback target. These checks exercise neither private HTTPS nor a device update.

For Firefox run `python3 tests/integration/flutter_firefox.py --rollback` on Linux with Xvfb and software OpenGL. It exercises deep links, history, focus, accessibility preferences and offline EPUB and comic checkpoints headlessly. The ten upgrade and rollback steps then use an isolated X display because the Kotlin baseline needs WebGL 2. Without `--rollback` only the Flutter checks run. Firefox 157 passed both paths with the temporary server.

### Saved books and offline startup

Details → Keep on this device saves the reading text and chapter markup or all pages of a comic. Scanned PDFs still require the server. When downloads are permitted, saving a reading position also keeps the current text chapter and its successor. Settings → Saved books reports storage, retries pending positions and protects unsent positions on removal. A paired TV keeps no downloads.

The existing `saved.books` index points to `book-<id>` and one-based `page-<id>-<page>` files in Android files, Apple Application Support or browser IndexedDB. Only a last-reader marker matching this server can restore the offline screen. Its disconnected transport cannot submit changes. A confirmed account replays pending positions using the server revision and the order of blocks or pages. A later local move stays queued if an earlier reply arrives. Sign-out never assigns a pending position to a different account.

The reader route uses [Ktor conditional headers](https://ktor.io/docs/server-static-content.html) for fixed asset names. The server validates the bytes of the selected representation on revalidation. A rollback can restore a file with the same size and modification time. The server tests switch both gzip and identity files while holding those values constant. The startup check also requires an empty 304 response from the packaged server for each matching script and renderer request.

The release build mirrors the Kotlin web distribution’s gzip copies for the existing static server. The worker checks asset integrity on installation. It keeps a versioned list of public shell files under `/reader/`. Each online navigation checks the entry page on the server. Only a matching version and navigation ID allow reuse of the installed files before trying the network. A worker restart or missing ID restores network-first loading. No API results or query values are part of the cache. `flutter_saved.py` switches the entire browser context offline before reloading, turns a page, reconnects and checks the acknowledged position. Run the test on loopback with both Chromium and WebKit. Service worker installation requires a secure context.

### Interrupted edits and study reviews

The browser, Android and iOS use Kotlin’s existing `notes.waiting` and `cards.waiting` formats. Queue names include the server path, account type and reader or paired device ID. A card grade contains only the review ID, revision, recall result and operation ID. Failed note submissions retain the words needed to recover the edit. A TV can queue grades and uses the display header. Only reader sessions can replay pending note edits.

The browser shares Kotlin’s IndexedDB coordination database, sequence marker and Web Locks. A tab rereads the queue before each mutation, releases the storage lock during HTTP, and acknowledges only the operation it sent. Unreadable queues stay intact. Unassigned changes from older clients require an explicit choice in Settings and a fresh account check. Conflicting versions stay on the device until the reader chooses one. Keeping the local version uses the revision seen during comparison.

Run `python3 tests/integration/queue_visibility.py --flutter` after assembling this revision of the release reader. It stresses two tabs under Web Locks, IndexedDB alone, a combination of both and an insecure test origin. It checks that closing the lock holder releases its turn, a different browser context sees no data and a stale sequence cannot overwrite newer work. The counter is synthetic. Run again with `--engine webkit` and `--engine firefox`. While the Kotlin source is available, use `--mixed` in place of `--flutter` to give one tab the old implementation and the other the new, then reverse them.

`flutter_queues.py` interrupts a grade, checks the saved fields, reloads and checks the server acknowledgement. It then interrupts a note and changes it in a second session. The test compares both versions and checks the revision on the conditional write. Run it against disposable data only. Downloads and offline book positions need separate checks.

### Reading appearance and bookmarks

Web storage, Android shared preferences and iOS defaults use the same names as the Kotlin clients. The native preference bridge allows only known display preferences, note ownership and pending queue keys. Page tone, text scale, typeface, line spacing, margins and justification inherit device defaults until changed for a book. **Make default** promotes those overrides. **Use device defaults** clears them. Other settings remain untouched. The Focus speed, ceiling, grouping, punctuation delay and typeface belong to the device. The reader restores the selected mode for this reader and book. Links into a passage open on the page. Focus and Listen wait for Play.

Android supports the existing opt-in `reader.hyphens` setting in Settings and Page display. The Android paragraph dictionary proposes line endings off the UI thread. Flutter drops suggestions that do not match its measured line breaks, including differences from inline styles or custom fonts. Headings, epigraphs and original text offsets stay intact. Web and Apple retain ordinary line wrapping. Run `flutter test test/hyphenation_test.dart test/paragraph_run_test.dart` for reflow, mapping, stale responses and missing dictionaries.

The device accessibility page uses the Kotlin `a11y.*` preferences. System motion and text weight preferences still apply. The screen reader can announce either the presence of a highlight or just the words inside the displayed range. Page line and paragraph spacing, first-line indent, margins, letter and word spacing use Kotlin presets and numeric overrides. Page breaks, scroll positions, copies, highlights and footnote targets map through to the original UTF-16 text. Headings, epigraphs and the opening body paragraph stay flush. Android automatic hyphenation still needs a renderer check. Focus defaults to Inter and 350 words per minute, with steps of 250, 300, 350, 400, 500 and 600. Drag the last 60 logical pixels on the right edge to move between steps.

Bookmarks belong to the signed-in reader. The chapter sheet lists them in edition order and opens the saved UTF-16 position after pagination changes. A paired display uses only its display routes. The disposable server check verifies duplicate adds, retrieval across sessions and deletion.

### Library and discovery

The paginated Library grid retains sorting, filters and scroll when details open. Search uses the existing ranked catalogue endpoint after 250 ms of quiet input, or 350 ms on TV. Matching notes from the reader’s projected Notebook index can arrive later. A result opens its book, note passage, author, series or named X-Ray entry. Intelligence permissions gate people, places and Ask. Only tapping Ask passes the question to chat. The paired display uses the display routes and remote keyboard.

The device stores up to eight successful searches in the Kotlin newline format at `search.recent`. Prefixes collapse into the completed term. The reader check and history write share a storage lock. Changing the stored owner or signing out clears the list. TV search does not record history.

Use `tests/integration/flutter_home.py --search --screens <new-directory>` for the paired browser comparison. `test/reader_search_test.dart` checks ranked results and passage return across all twelve layouts, delayed responses, denied Intelligence access, history ownership and remote navigation at two TV densities.

Author and series IDs may be text or JSON numbers. Treat them as opaque on navigation and preserve leading zeroes.

Author pages filter large catalogs locally. The series page uses the server’s reading order, next book and missing volumes. Book actions update a single rating or list flag at a time. Start over requires confirmation and leaves the library provider's own position intact.

### Account, activity and notifications

The account menu opens Inbox and Reading activity directly. Inbox never displays the body of a reply waiting for a later chapter. Reading activity groups daily minutes, streaks, totals and each book’s finish dates. The charts use the device’s current UTC offset. Goal edits include the revision on screen. Reload after a conflict before submitting another edit.

Settings opens the server-backed preferences, data counts, AI reading log, administrator feedback, library accounts and device list. Each preference update sends only one choice. The server stores alert routing and reminder choices. Only a reader session offers linking additional libraries, clearing Ask history and editing goals or finish dates. TV uses the paired display endpoints.

## Connected Notebook

The app loads the reader’s own cursor pages and projects pending edits over them. Search accepts ordinary words and exact tags. Filtering by book uses its ID when available. The reader can pin entries, change the sort order, follow a saved passage, inspect history or open the editor. On a paired display, focus previews the note and Select opens its passage. Only a personal reader can start a new note. The selected book’s checkpoint identifies the paragraph. The editor saves its absolute UTF-16 position and the original quote.

Select notes is available to the individual reader. A paired display cannot run it. `domain/proposal` reproduces Kotlin’s on-device suggestions and validates each block against the selected notes. A proposal can use local tag counts but cannot link an unselected note. No provider is involved. The reader reviews the selection, its passages, the source of each change and the before/after text. All switches start off. The text view includes the same changes and reasons for rejection.

`data/note_changes.dart` submits only included edits through the existing note operations. Each edit carries the revision shown. The reader resolves concurrent changes against the newer words. A retry keeps the ID of a created note and skips completed steps. Undo restores previous revisions in reverse order and leaves a subsequently edited note alone. This review and retry state lasts only while the page is open.

Practice uses a temporary list. Again puts a prompt at the end. Only the separate due-card review writes grades. Opening a note or changing its pin requests no explanation.

- Compare Kotlin and Flutter with `tests/integration/flutter_home.py --notebook --screens <new-directory>` on the two local browser builds.
- Run `tests/integration/flutter_notebook.py` on the isolated Flutter distribution to check pin persistence, passage offsets, an exact tag, a single note write, a local proposal, explicit acceptance and undo in Chromium and WebKit.
- Run `test/notebook_workflows_test.dart`, `test/notebook_connected_test.dart` and `test/note_facts_test.dart` for the twelve layouts, AppFlowy and accessible editing, rotation, shortcuts and data rules.
- Run `test/note_proposal_test.dart` and `test/note_proposal_ui_test.dart` for selection, rejection, interruption, conflicts, lost responses and revision-aware undo.

## Code map

- `lib/reader/application.dart` scopes presentation state to a session. The browser keeps the owner cookie separate. A reader’s permissions determine available tabs.
- `lib/reader/workspace.dart` and `library_session.dart` hold the active destinations and scoped image cache. Discovery ignores unread recommendations when choosing a resume hero.
- `reading_session.dart`, `page_layout.dart` and `lib/data/reading_journal.dart` separate layout, explicit playback, UTF-16 anchors, minimum reading time and serialized writes. A conflicting save asks which location to keep.
- `annotation_editor.dart` shares `ManuscriptView` with the Playground. The server annotation API stores text. Screen readers use a native multiline field for this text. Keep the simulated rich documents confined to the Playground.
- `notebook_index.dart` keeps a reader-scoped index of cursor pages, including older results when searching. `note_browser.dart` presents filters. Wide screens keep the preview beside the list. The editor can hide its sidebar. Narrow screens show one selected note and return to the filtered list. The TV can send a passage to the signed-in reader’s drafts.
- `domain/study_entry.dart` preserves existing reflection, recap, explanation and flashcard markers. The editor and history flows keep the note revision. Only the server schedules the next review. Retries of the same grade reuse the same operation. The offline queue holds grades through disconnection.
- `data/notebook.dart` provides draft handoff, history restoration, review, suggestions and placement. The synthetic contract probe verifies a paired TV draft completed on the phone, revision conflicts, stale grades and device revocation. The two editor paths have layout and input tests including the landscape keyboard.
- `ask_controller.dart` uses the server’s conversation service. An unprompted page open requests no generation. Qualification of provider sign-in, model execution, voice and rich answers remains separate.

The first connected build is an integration checkpoint. Keep the Kotlin clients available for reading and rollback while parity, physical devices, downloads, offline recovery, account management, setup and administration are still in progress.

## Apple account preview

[Apple account sources](../../shared/accounts/src/ios/swift) belong to the shared account module. XcodeGen reads them directly for the original app. Flutter resolves the same folder with `WORDPERCH_ACCOUNTS`, and `tools/dev/flutter-native` stages the same sources inside the temporary build. The [synthetic Swift checks](../../shared/accounts/src/iosTest/swift/PlanChecks.swift) stay outside both targets.

The Flutter target matches the existing iOS 17 minimum. The debug simulator supports the same optional ChatGPT account controls, browser callback and Keychain slots as the Swift host. Both the native module and Dart entry point require the preview flag. Ordinary debug and unsigned release builds leave it off. Use the Mac through the approved remote workflow.

```sh
tools/dev/verify-ios-accounts
WORDPERCH_ACCOUNT_PREVIEW=1 tools/dev/flutter-native simulator
python3 tests/integration/flutter_apple.py
```

The first check uses signed synthetic identities. The simulator rehearsal restores reader state and checks Inbox delivery. Neither check spends an allowance or qualifies real Apple sign-in.

## Android account preview

Android phone and tablet debug builds reuse the existing account runtime, Android Keystore and external browser. The Flutter channel carries the server origin, reader, account command and a bounded reply. Credentials stay in the native vault. Signing out of the reader does not transfer an account to the next reader. TV hides the preview, and release and profile builds omit the runtime.

Run the upgrade rehearsal below to check ChatGPT slot switching, OpenRouter visibility and Back without starting authorization. It uses a disposable emulator and synthetic server. This does not qualify real sign-in or personal inference.

## Native checks

The default mobile entry point delegates to `lib/native_main.dart`. The Web Playground stays in `lib/playground.dart`. The production builds stage an isolated copy without synthetic jackets. Read the beta version from the repository and set `WORDPERCH_BUILD_NUMBER` explicitly for a planned release. The local test default is 201. These commands build candidates only.

```sh
tools/dev/flutter-native android
tools/dev/flutter-native emulator
tools/dev/flutter-native emulator-upgrade
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_native.py upgrade
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_editor.py phone
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_editor.py tablet
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_native.py tv
```

Complete the server and Flutter web checks above first. Use the repository emulator SDK with API 36 default and TV x86-64 images, a JDK and KVM. The NixOS build uses a separate SDK for Flutter plugins. The Android release candidate is unsigned. The ordinary emulator build has a preview suffix. The upgrade APK uses the existing ID. The rehearsal signs temporary copies of both debug packages with a single disposable key. Use that variant only on a disposable emulator. It must never be distributed. The test upgrades a Kotlin debug installation in place, restarts, rolls back, signs in again, then upgrades again. The phone fixture enables Reduce transparency before first launch because rendering the old Kotlin glass shader with SwiftShader crashed the API 36 emulator during rollback. It verifies the saved-book file and preference index before and after rollback, that the setting survives and that the Kotlin Home screen offers Start Focus after rollback. Full-transparency device checks remain separate. The TV check uses D-pad input, verifies a saved page with the server and revokes the display.

### Signed Android replacement and rollback

Run `tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_update.py` with a JDK, the Flutter SDK and the Android emulator SDK above. It builds and signs temporary APKs under one disposable certificate. A Kotlin debug harness seeds six synthetic preferences and a later debug harness reads them back. Only release APKs launch. Each replacement uses Android's normal package update path with the existing ID. There is no uninstall, data clearing, downgrade flag, real server or owner key.

On the API 36 Pixel 6 x86-64 AVD, Kotlin 0.1.0 (200) → Flutter 0.1.0 (201) → Kotlin 0.1.0 (202) retained the same UID. Each release showed the saved Spanish language and validated an empty address in Spanish. The final read checked language, reduced transparency, Focus speed, per-book mode, hyphenation and indentation. This complements the separate debug test with sign-in and offline data. A rollback package needs the installed signing identity and a suitable version code. Physical devices, production identities and actual distribution remain separate.

### Android TV compatibility and rollback

Build the separate release with `tools/dev/flutter-native tv-household` at the default test build 201. Use a disposable local TV emulator with the release browser, packaged server and JDK ready.

```sh
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_native.py tv-household
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_tv_update.py
```

The first test signs the APK under an ephemeral identity and exercises the app from an empty device. The second builds the Kotlin household variant with an isolated Android user directory. It signs both Kotlin builds and the Flutter APK under one temporary key for a different fresh Android TV emulator. No command uses a paired TV or installs an app for the owner.

On the API 36 x86-64 TV emulator, the release at 65934cf6 passed pairing and revocation, the remote and companion controls, Focus and Listen, search and returning from a highlight. In a separate run, Kotlin 200 paired with a synthetic account. Flutter 201 reused the same display and UID without a second approval, turned a page and resumed after restart. Kotlin 202 required a fresh pairing on rollback, as expected after transfer to protected storage. The server retained the same position. The complete build, signing, upgrade and rollback sequence passed in a single run. The same sequence passed again using the 29.4 MB x86-64 Flutter TV release. To reproduce the smaller build, run `tools/dev/flutter-native tv-household x86_64` and append `--single-abi` to the TV update test above. Approval of a real TV upgrade and validation of its installed signing identity are separate from these tests.

### Interrupted Notebook edits

The Android editor checks use disposable API 36 Pixel 6 and Pixel Tablet profiles, a loopback server, synthetic passages and the preview APK. Type two lines across a rotation using both the accessible field and AppFlowy. Verify the displayed paragraphs, stored text and UTF-16 quote length. Reopen the note and replace both paragraphs with Ctrl+A and Backspace. The test uses a virtual USB keyboard because the ADB key combination lost the Ctrl modifier on API 36. The widget test separately forces an active composing word. Disconnect the fixture before saving and check the reader-scoped queue and waiting status. Stop the app, reconnect and verify exactly one revision with unchanged passage anchors. Synthetic screenshots stay in the ignored `apps/flutter/build/native/editor` directory. ADB input and Flutter key events cannot qualify a physical keyboard or a screen reader.

On the web, `tests/integration/flutter_queues.py` also checks the saved edit, sync count and comparison prompt after a competing change. Keep the last loaded entries visible through a temporary connection failure. Reconcile the server copy when the queue shrinks, and clear remote rows on an authorization failure.

### Android release startup

Build `tools/dev/flutter-native android`, then run `tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_startup.py` with a JDK. This signs temporary copies with a disposable identity. On the same new API 36 emulator the check starts each client with an empty installation, checks the server field, discards the first launch and samples five process cold starts. Each sample reads Android's TotalTime and the process's proportional set size (PSS) three seconds later. It measures the initial Activity draw. Sign-in, usability, real GPU behavior and frame pacing are separate checks. Append `--screens <new-local-directory>` for final Kotlin and Flutter screenshots from the empty fixture.

Baseline after c9aeb2b3 using the Pixel 6 profile, x86-64 SwiftShader, Kotlin 0.1.0 (200) and Flutter 0.1.0 (201).

| Client | First draw median | Slowest | Median PSS | Unsigned APK |
| --- | ---: | ---: | ---: | ---: |
| Kotlin | 173 ms | 235 ms | 50.2 MiB | 15,700,917 bytes |
| Flutter | 783 ms | 816 ms | 86.5 MiB | 79,881,710 bytes |

Flutter was slower here. The universal APK includes 77,886,864 bytes of libraries across ARMv7, ARM64 and x86-64. This is a local artifact size, not a per-device store download.

With the restored native server entry step, a second complete comparison measured 172/194 ms Kotlin and 694/736 ms Flutter (median/slowest), with median PSS 49.6/87.3 MiB. A previous run exited at the Android activity launch command with code 255 before obtaining all samples. It is excluded from the numbers. The diagnostic rerun did not reproduce that error. The captures match the original two-line heading, book and server outlines, short address hint and primary action on this profile. Minor differences in text metrics, cursor and Android system chrome remain.

### Architecture-specific Android packages

For a known Android processor, pass its ABI explicitly to `tools/dev/flutter-native android` or `tools/dev/flutter-native tv-household`. Supported values are `armeabi-v7a`, `arm64-v8a` and `x86_64`. With no ABI argument the output remains universal. A single-target build is written separately to `apps/flutter/build/native/<target>/<abi>/reader.apk`. The script checks the compiled engine and app and rejects a package with extra native architectures. This only produces unsigned local artifacts. Keep the established application ID, signing identity and update sequence when comparing releases.

Build `tools/dev/flutter-native android x86_64` in addition to the universal APK and append `--compare-abi` to the startup test for a third measurement on the same emulator. These build 201 packages had the original application ID, Android 26 minimum and Android 36 target. Each contained only the requested architecture. ARM measurements here cover package inspection only.

| Target | ABI | Unsigned APK |
| --- | --- | ---: |
| Android | arm64-v8a | 27,758,349 bytes |
| Android | x86_64 | 29,373,196 bytes |
| TV household | armeabi-v7a | 26,101,535 bytes |
| TV household | x86_64 | 29,373,780 bytes |

On the same API 36 Pixel 6 emulator with five measured cold starts per build, Kotlin 200 measured 188 ms median and 208 ms maximum with 50.2 MiB median PSS. Universal Flutter 201 measured 728 ms and 766 ms with 86.9 MiB. The x86-64 Flutter build measured 709 ms and 744 ms with 86.9 MiB. The smaller APK cuts local package size by 63%. The cold-start and memory gaps remain. Both Flutter captures showed the same server entry screen.

### Device checks

For an explicitly authorized BRAVIA compatibility check, build with `tools/dev/flutter-native tv-preview` and run `tools/dev/lock bravia -- python3 tests/integration/flutter_bravia.py --verify-install`. This uses the isolated `com.wordperch.app.preview` ID. It requires a connected TV with the original app, no existing preview and support for package replacement prevention. It checks the hash, selected ARM ABI and Leanback registration and then removes its own preview. It does not launch the app or verify navigation and playback. If the connection is interrupted, inspect the preview slot before trying again.

For a separately authorized navigation check, add `--verify-navigation` to the install check with a JDK and the disposable Kotlin server fixture available. The TV must be idle at the launcher. `--wake-idle` explicitly permits waking a sleeping display there. The test starts the preview, enters a loopback address through an ADB reverse tunnel, pairs only to the synthetic library, advances a page, verifies a nonzero position on that server and checks Back. It drops the tunnel on exit. If it woke an idle launcher it restores standby while that launcher remains idle. It stops sending input if another app takes focus. Run `python3 tests/integration/test_flutter_bravia.py` to test these guards without a TV.

The local 0.1.0 (201) ARM debug preview on BRAVIA, Android 12 API 31 with a 1080p logical display, passed launch, pairing, D-pad page turn, persisted progress and Back to Home. The script removed the preview and verified the unchanged original package path. These results cover ADB key events and Android UI accessibility labels. Physical keypad feel, assistive speech, media interruption and a signed in-place upgrade require separate verification.

For a release-mode check use the same locked BRAVIA command with `--release-preview` and JDK 17. The default build remains the debug preview. The release check builds the TV variant in a temporary export of HEAD, changes only the Android application ID, and signs it with a disposable key. It verifies the ID, version code, non-debuggable package and signature before contacting the device. It uses the same launcher, original-installation, playback, input, removal and standby checks. Navigation and waking an idle launcher still require the corresponding flags.

The isolated release preview from `5a836cf3` (0.1.0 build 201, armeabi-v7a) on BRAVIA API 31 passed launch, synthetic pairing over ADB reverse, page turn, persisted progress and Back to Home. It returned to standby and removed the temporary installation. Android reported 3,163 ms for a single cold Activity draw after installation. This does not measure time to first interaction or establish a comparison with the Kotlin reader. The installed identity was never replaced.

### TV upgrade and rollback

Use JDK 17, the Android 36 SDK with build tools 36.0.0, a configured Flutter SDK and the disposable reading fixture prerequisites. Both commands build two Kotlin and two Flutter TV releases from source. Fetch Git history for the pinned Kotlin commit first. Start with an empty preview slot. Run the emulator check before any separately authorized physical check.

```sh
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_bravia_upgrade.py --emulator
tools/dev/lock bravia -- python3 tests/integration/flutter_bravia_upgrade.py --verify-upgrade
```

The second command requires the TV to be idle at the launcher. Add `--wake-idle` only with permission to wake it. The four releases share a disposable signer and the preview application ID. The test checks signatures before device access, verifies version, UID and APK bytes at each replacement, refuses an occupied preview slot and removes only its own verified installation. The rollback is a newer build of the old Kotlin source. This preserves app data through normal Android package upgrades.

On both an API 36 Android TV emulator and the ARMv7 BRAVIA API 31, Kotlin `db864662` (200) paired with a synthetic reader over a loopback tunnel. Flutter `f132fde1` (201) inherited the pairing, advanced a page by D-pad and retained the position through restart. Kotlin (202) required approval again. After revoking the first pairing on the disposable server and granting a new one, Flutter (203) opened the book's Continue reading action with the same position. The BRAVIA returned to standby with the preview removed and the installed reader path unchanged. This covers isolated package replacement and ADB input. The production signer, physical remote and assistive speech still need separate verification.

Add `--measure` to either upgrade command to repeat three paired, process-cold launches per client on the same TV. Android reports the Activity draw and the process’s proportional share of memory (PSS) at Home. The time to observe Start reading includes ADB checks, UIAutomator and network latency. Treat it as an upper bound. Compare for regressions, without requiring Flutter to beat Kotlin.

In the isolated upgrade rehearsal with the release APKs from `db864662` and `0ea3d545`, the BRAVIA 4K VH2 (Android 12, API 31) and API 36 TV emulator both paired over ADB reverse, restored the session, retained a D-pad page turn after restart, required approval on rollback and restored the new pairing on re-upgrade. The physical check returned the TV to standby, removed the verified preview and confirmed the original installation path. No user sign-in or live library was used.

| Device | Reader | Median draw | Slowest draw | Median time to observe Start reading | Median Home PSS |
| --- | --- | ---: | ---: | ---: | ---: |
| BRAVIA | Kotlin 200 | 381 ms | 381 ms | 3,723 ms | 58.8 MiB |
| BRAVIA | Flutter 201 | 358 ms | 358 ms | 2,835 ms | 71.6 MiB |
| TV emulator | Kotlin 200 | 180 ms | 195 ms | 4,643 ms | 63.0 MiB |
| TV emulator | Flutter 201 | 593 ms | 674 ms | 2,625 ms | 92.5 MiB |

The sample sizes are small. The automation uses remote key events. Human remote feel and assistive speech cannot be inferred from these results.

For Apple checks use a Mac with Flutter on PATH, CocoaPods, Xcode and an iOS simulator runtime. Start from the project root under the Mac lock. Build signing and distribution are separate decisions.

```sh
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- tools/dev/flutter-native iphone
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- tools/dev/flutter-native simulator
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- python3 tests/integration/flutter_apple.py
```

The iPhone build uses no distribution signature. The simulator test creates temporary devices, seeds only synthetic legacy preferences and checks requests against a loopback fixture before and after restart. After restore it removes and reinstalls the app on that temporary simulator and checks for any contact with the old fixture over six seconds. Vision checks the visible book title and the fresh server entry screen. It removes the devices on exit. The test also seeds a saved book with a pending position in Application Support and verifies that a newer, further server position replaces it without losing text. The packaged server is exercised separately.

#### Replacing the SwiftUI host

A preferences-only import skips a critical launch path. iOS can reconnect the SwiftUI scene from the installed Kotlin reader after replacing the executable. If it reconnects an empty application scene with the old delegate, the native host attaches the standard Flutter scene delegate and Main storyboard. Existing Flutter scenes, populated windows and other scene roles keep their normal lifecycle.

Build the pinned Kotlin reader at `db864662` with XcodeGen, Java 17 and Xcode for the same simulator architecture. Use the Debug scheme configuration, build number 200 and no signing. Keep that `WordPerch.app` outside the Flutter build directory. With both simulator builds on the Mac, append this option to the final command above, using the actual path on that Mac.

```sh
python3 tests/integration/flutter_apple.py --kotlin-simulator /path/to/Debug-iphonesimulator/WordPerch.app
```

This mode starts the original app on each new simulator, keeps an offline reading position pending and then replaces the app in place. It verifies import, restart, rollback to Kotlin, return to Flutter and clean reinstallation. The old app must ask for a fresh sign-in after migration because the imported session is in the Keychain. The check uses a disposable loopback server and locally injected background notifications. Production signing, APNs delivery and physical-device interaction require separate checks.

### Local Apple archive rehearsal

The release archive must contain `WordPerch.app/WordPerch` under `Products/Applications`. The regular local Flutter build keeps `Runner.app`. Both paths use the same production entry point, locked dependencies and Swift sources. The staging script excludes sample jackets, local signing files and build output.

On a development Mac, run this from a trusted checkout with Xcode, CocoaPods and Flutter on PATH. When using a configured remote Mac, send the command with `tools/dev/lock mac -- tools/dev/remote run mac --role ios --` as above. Supply a new empty folder. The rehearsal creates an unsigned device archive and verifies its identity, version, executable, platform and Flutter frameworks. It does not install or upload an app.

```sh
out=$(mktemp -d)
tools/release/flutter-archive 201 "$out" --unsigned
```

If the Mac already has the pinned pub packages, set `WORDPERCH_OFFLINE_BUILD=1` to use them without contacting the registry. The lockfile still applies. Signing stays in the existing release workflow. The archive tool selects XcodeGen for commits that ship `apps/ios/project.yml`, then the Flutter workspace once that project is gone. The device helper retains its signature, entitlement, profile, team and identity checks. Unsigned tests cannot qualify an in-place upgrade.

### Safari launch on Apple simulators

With Flutter, OpenSSL, Swift and Xcode on the Mac, run the following under the Mac lock. The server binds only to loopback. The test creates a one-day local certificate and trusts its issuer only on the two new simulators. It uses a synthetic setup response, a signed-out reader and the release web files.

```sh
tools/dev/lock mac -- tools/dev/remote run mac --role ios --back apps/flutter/build/safari-check -- bash -lc 'tools/dev/flutter-reader && python3 tests/integration/flutter_safari.py'
```

Safari must reach sign-in from a fresh profile and again at `index.html?launch=2`. On the second launch the server refuses both JavaScript entry points. HTTP responses use `no-store`. Apple Vision checks the visible controls in each screenshot to catch a blank frame after a successful request. Keep the captures in ignored build output. On iOS 26.5 the iPhone 17 Pro and iPad Pro 11-inch M5 simulators both showed the sign-in form in both cases. This passed again after the launch and recovery changes at `27158212`. This check leaves the synthetic API available and does not exercise the private origin or physical hardware.

### Physical iPhone

For a physical iPhone check, use exactly one paired USB phone with the current app installed. After building the unsigned iPhone release on that Mac, run the following with the existing Mac login and local development profile. The default only signs and verifies a temporary copy. It leaves the original build intact.

```sh
tools/dev/lock mac -- tools/dev/lock iphone -- tools/dev/remote run mac --role ios -- python3 tests/integration/flutter_iphone.py --console
```

For an authorized startup check, unlock the phone and append `--verify-launch`. The script requires an empty `com.wordperch.app.preview` slot. It removes URL registrations, checks isolation of the preview keychain group, checks that the process survives startup, removes its temporary installation and compares the original version and build. If the device disconnects, inspect the preview slot before retrying. This check does not establish upgrade, sign-in, playback or interactive parity. It does not enroll devices, register identifiers, export signing keys or upload a build.

### Session transfer

The native channel snapshots the old address and cookie jar. Flutter checks host, path, session type and transport, verifies a protected copy by reading it back, then asks the host to clear the old jar only if the snapshot still matches. The old app sees an empty list after rollback and asks for another sign-in. Reinstalling Flutter imports that newer session. A rollback sign-out clears the former protected session. A fresh iOS install uses a different Keychain namespace. The standard release requires HTTPS. The `tv-household` release preserves the previous Android household port forward only on Leanback displays. It allows HTTP to `127.0.0.1` or `localhost` with no subdomains. A phone, a background refresh or a stored address cannot enable this exception. Debug builds use their own development policy.

Run `tools/dev/flutter-native tv-household` for the separate unsigned compatibility build. It uses the original application ID and excludes the account preview. Do not distribute the TV build publicly. The normal Android release remains `tools/dev/flutter-native android`. Neither command signs, installs or changes a running device.

Keep plugin migrations under review. The current AppFlowy dependency tree uses a keyboard plugin that still requires CocoaPods and Android plugins using the Kotlin Gradle plugin. The Android host uses Java and the Apple host uses Swift. Neither host contains a second reader UI.

## Rehearsing the build without Compose

Run `python3 tests/integration/flutter_retirement.py` from a committed checkout with the Android, Flutter, Linux, Node, ImageMagick, Docker and Playwright prerequisites. The Linux package requires Java, `secret-tool` and `xdg-open`. The NixOS packager supplies them. Install Chromium, WebKit and Firefox for the same Python environment. The test exports the committed tree unchanged to a temporary directory. It fails if the former UI modules, Compose convention plugin or old client lockfile reappear. The server, connector, shared contracts, translations, account bridges, migrations and fixtures must build from the export alone.

Read the dependency audit in [the migration record](flutter-migration.md#source-retirement). The Kotlin reading fixtures still run on Node and the JVM. Their Wasm dependency lock lives at `kotlin-js-store/server/package-lock.json`. Verify with `tools/dev/gradlew :kotlinWasmStorePackageLock :shared:core:wasmJsNodeTest :shared:core:desktopTest`.

The suite also checks contributor links, release targets, the Android and iOS version fields and Conventional Commit hooks. The iOS project uses the Flutter build version directly.

The Flutter release rehearsal invokes the same preflight code as the release tool, with a disposable home. It verifies the visible version, build comparison and release notes link. It requires both Chromium and WebKit for startup and graphics recovery, a painted Notebook merge preview, Skip, a lost receipt on Accept all, saved citations and narrated evidence. Each check must succeed before the next starts. The existing household build continues to select Kotlin while its web project remains in the archived commit. It also runs the Flutter private-book contract with a nested upstream URL. The original worktree and household installation stay untouched. This checks a clean source export with local tool caches. It does not claim independent network reproducibility or Apple hardware support.

The clean rehearsal on `0508e1bc` passed server, connector and shared tests, the web and native builds, browser startup, three-engine installation, reader and stock Kavita checks. The later preflight, queue stress checks and launcher verification can also be run separately before repeating the full export. Retain the recovery clients until hardware and distribution checks pass. Before removing the original directories, switch or retire the Kotlin targets still named in the main gate, remote builds, household and Apple packaging, preview scripts and legacy integration runners. The comparison requires a separate frozen checkout. Keep the server contracts and rollback tests independent of the current UI.


### Rehearsing a release package

Run `python3 tests/integration/flutter_retirement.py --package` on the Linux builder with the prerequisites above, JDK 17, Go and the repository Android SDK. This separate check exports HEAD without the legacy hosts. It builds two private TV APKs, creates a temporary Android signing identity and uses a placeholder server and browser for the prior release. It exercises the packaging step after a successful test run. It never runs the update command or contacts a device.

The candidate uses a real server distribution, web reader and matching TV build number. Staging requires the same certificate as the prior package, the original application ID, a non-debuggable release, the backup and restore tests, a disposable Kavita library and both browser engines. The rehearsal stages a browser patch and checks that the launcher, server and TV package survive unchanged. The selected release must stay on the prior build.

After the legacy hosts leave the source tree, the normal release tool builds Flutter from the archived commit. It requires the existing workstation Android debug keystore used for the paired TV. A missing key or certificate mismatch stops packaging. The independent installed-certificate check still applies when updating the TV. A browser-only patch cannot switch client frameworks or change native host files. Actual distribution, signed device upgrades and rollback still require separate qualification.
