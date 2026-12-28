# Flutter client verification

Follow [#252](https://github.com/StevenBuglione/wordperch/issues/252) for the current qualification status. The [interactive review](../../apps/flutter/README.md) uses synthetic data. The [deployment checks](https://github.com/StevenBuglione/wordperch/issues/253) remain separate from merging source changes. Verify signing identities, continuity and rollback before replacing an installed client.

## Connected screen review

[Issue #256](https://github.com/StevenBuglione/wordperch/issues/256) tracks connected reader layouts. [WordPerch Studio](studio.md) runs ReaderApplication with disposable data. Use the connected build with an isolated Rust server for contract, persistence and recovery checks.

| Surface | What to try with a disposable account |
| --- | --- |
| Home and details | Open the centered cover for details. Check the chapter list and resume action against a saved position. Verify the fallback jacket on a book with no art. |
| Library and Search | Sort a filtered shelf, search, then go back. Check that the order and scroll position survive. Search from Home should return to Home. Series and Authors also have an optional tab setting. |
| Page, Focus and Listen | Reveal controls, switch modes, change speed, pause and reopen the book. Check X-Ray → Mentions against the reading boundary. On TV use the dedicated remote transport. |
| Chats | With Intelligence access, open a blank draft. Attach and remove a book with the plus and close controls. Switch tabs and open history without sending. Reload a saved thread and verify its chapter boundary. |
| Notebook | Open a note, hide and restore the list on a wide screen, edit and save, then reopen the source. On TV follow a highlight back to its page. |
| Account | Check the existing settings, administration and sign-out paths for each role. A restricted reader must have no Chats tab or X-Ray shortcut. |

An empty chat draft does not attach the library. Only supported context can go into a request. Model, speech and voice availability still depends on the connected account, permissions, client and server. Do not use the archived Playground's simulated voice editor, generated media or scripted study results as evidence of a connected capability.

Run the Flutter checks and the disposable server checks below. The browser scenarios in `tests/integration/flutter_reader.py`, `flutter_chats.py`, `flutter_lookup.py` and `flutter_history.py` cover the main transitions. Use `flutter_pane.py`, `flutter_study.py`, `flutter_focus.py`, `flutter_listen.py` and `flutter_voice.py` for the in-book interactions. The voice tests use fixtures. They do not qualify a live provider.

## Development container

The development image in `deploy/Dockerfile` packages the production Flutter reader. Build from the repository root. The test uses a random loopback port, a temporary database and volumes, the existing unprivileged service account and a read-only root filesystem. It requires Docker and Python Playwright with Chromium, WebKit and Firefox.

```sh
image_id=$(mktemp)
docker build -f deploy/Dockerfile --iidfile "$image_id" .
python3 tests/integration/flutter_container.py "$(cat "$image_id")"
```

`python3 -I tests/integration/server_image.py` builds the same layout offline from the Nix image (`nix build .#wordperch-image`) and this checkout's Flutter reader, and prints a local tag to pass instead. `--revision <commit>` builds the server that commit built.

The check verifies the files in the image, opens the owner setup page under `/private/reader/`, tests offline install assets and restarts the container with a synthetic owner. It removes its container and volumes and leaves the local image for inspection. The existing `tools/verify install` scenarios also check the Flutter loader and CanvasKit renderer. The [development install](../../deploy/README.md) remains separate from the household rollout.

## Disposable stock library

Build the Rust server (`tools/dev/rust-gate conformance-build`, then set `WORDPERCH_RUST_SERVER`) and the browser distribution with `tools/dev/flutter-reader`. Every disposable server check runs the Rust server ([`tests/integration/servers.py`](../../tests/integration/servers.py)). Run the following from the repository root with Docker and Python Playwright available.

```sh
tools/verify household --subpath
tools/verify household --private-ca
tools/verify household --same-origin-replacement
python3 -I tests/integration/offhost_restore.py local
```

Despite its name, `tools/verify household` provisions a temporary stock Kavita and a disposable server. It never uses household settings. The first two cases open a private synthetic EPUB at a saved offset in Chromium and check the visible title, passage and reader controls. The private CA check needs OpenSSL. The replacement case checks that only the new library is active, and that a reader can explicitly restore the matching checkpoint without inheriting a different account’s access.

The local restore check uses the same recovery set as the second-host rehearsal, entirely in a temporary folder. It needs the pinned stock image already present and a Linux host able to run that image’s Kavita binary, including ICU and OpenSSL. It verifies the restored release files served over loopback, two independent readers, positions, originals, notes, bookmarks, session revocation, display reapproval, new writes and incomplete recovery sets. No device or deployed state is involved.

Build the Rust server as for the [disposable stock library](#disposable-stock-library), then run `tools/dev/flutter-reader`. With Docker and Playwright available, run `python3 tests/integration/flutter_kavita.py`. This starts the existing sample stack on a free loopback port with a temporary home. It ignores private library settings, loads ten generated EPUBs into the pinned stock Kavita container and signs in to the Flutter reader from separate Chromium and WebKit browser sessions. Chromium turns a page and bookmarks it. WebKit must resume the same title at that bookmark and remove it. The sample container and state are removed on exit.

For a manual sample run, leave `WORDPERCH_DEV_KAVITA` unset and use `python3 -I tools/dev/stack.py`. It serves the verified production browser bundle. Missing, mixed or preview files stop startup.

## Interface language

Settings → Personalize → Language, or Theme & text → Language on a phone, applies the device default, English or Spanish immediately. The reader stores `ui.language` on the device and uses the existing account preference when restoring a session. A delayed response cannot replace a more recent choice. Debug builds also expose the pseudo-locale. Book content, titles, user writing and provider responses keep their original language.

Run `python3 tools/i18n/flutter_catalog.py` after changing the [interface catalogs](../../apps/flutter/i18n) or the Flutter-specific labels in `apps/flutter/l10n/reader.json`. The review check detects stale generated Dart. Some dynamic messages and status labels still need translation.

`tests/integration/flutter_language.py` exercises the release reader in Chromium and WebKit with a disposable server. The Android and Apple simulator checks also exercise native preference restoration.

## Settings

Phones have one page of eight rows for an admin and seven for everyone else. [Settings on a phone](../v2.0/platform/phone-settings.md) lists them and where each earlier page went. The rest of this section describes tablets, the web and TV. Tablets and web keep primary navigation above the category list and the active panel. On TV, move down the category list to preview a section, press Right or Select to enter and Left to return. The signed-in reader and paired display use their existing account permissions. Administration opens separately after the owner check.

Reading speed changes time estimates. The Focus pace, Listen speed and player progress switch keep their own device keys. Voice and chats has the speech sample and the question history preference. Notifications has quiet hours and alerts. Notes and export leads to Notebook and personal backups. Account contains sign-out and profile deletion. The library label follows the public showcase name and uses the existing `serverName` preference.

Run `flutter test test/reader_settings_test.dart` in `apps/flutter` for the twelve layout presets, speed isolation and TV focus. Use the release browser tests in `tests/integration` for sign-out, language, notifications, archives and credential boundaries.

Sign-in identifies the selected server. Settings → About compares the packaged build with the public release information for that same server. Phones, tablets and browsers can open the server’s release notes. The TV keeps its version and library name in the settings footer.

Both packaging scripts take the version from `VERSION` at the repository root. Set `WORDPERCH_BUILD_NUMBER` to the build being tested for both packaging and `tests/integration/flutter_version.py`. Without an override the web reader identifies a development build and the native preview uses build 201. The browser check uses a disposable library, simulates a newer build and checks that the release notes open on the original server.

## Mobile browser startup

Build with `tools/dev/flutter-reader`. This creates a release Wasm application and a JavaScript fallback with local renderers, icons and fonts. The pinned SDK supports deferred administration on JavaScript. The script enables Wasm deferred loading when the installed SDK advertises that option. The AppFlowy browser probe needs `package:web` for Wasm. Only the temporary build has this adapter. Check the upstream probe and remove the adapter once the pinned package supports Wasm directly.

The [Flutter loader](https://docs.flutter.dev/platform-integration/web/initialization) checks graphics and WasmGC support. The reader also gates WebKit on the exception instructions required by Dart and excludes Safari versions before 26.2. See [Flutter WebAssembly support](https://docs.flutter.dev/platform-integration/web/wasm). A manual retry selects CanvasKit for the tab without touching the account, saved books or reading position.

WebKit uses single-threaded Skwasm. In the Flutter 3.50.3 WebKit check, worker rendering exposed semantics but never presented the first frame. Check that the splash disappears on both startup and reload. The offline shell pins and compresses deferred modules generated by both SDKs, including `main.dart_module1.wasm`.

### Pictures from WebKit on Linux are one frame old

WebKit 27.2 on Linux, the build Playwright starts, hands over the frame before the one Flutter just drew. Its `OffscreenCanvas.transferToImageBitmap()` is always one behind, in a page without Flutter too. The last frame of anything that comes to rest is therefore never shown until something else moves. On December 24, 2026 that looked like two faults in the reader: 9 of 24 menus without words, and a Home that turned into one flat colour after shaders were drawn out of sight.

Safari hands over the right frame. In the iOS 27.2 simulator 28 of 28 menus had their words, and Home, Library, a book's page and the page curl stayed drawn after the same shader steps. Don't work around this in the reader.

`tests/integration/browser.py` therefore starts WebKit with a kept drawing buffer, which cures the delay: 60 of 60 menus had their words. Start every WebKit through it, in a lab too. If a picture from Linux WebKit still looks wrong, compare it with Safari in a simulator before looking for the cause in the reader.

### No check makes a sound

Checks run at any hour on computers people use. Playwright starts Chromium with `--mute-audio`, but WebKit and Firefox have no such switch: a film check once played a clip in WebKit through the speakers at 5 a.m.

[`tools/dev/silent.py`](../../tools/dev/silent.py) gives everything a check starts sound addresses that lead nowhere, for PulseAudio, PipeWire, ALSA, SDL and GStreamer. Clips still play and keep time. `tests/integration/browser.py` applies it to every browser, whatever a check asks for, and the emulator starters, `tools/dev/look` and every sealed Python test import it. A new script that starts a browser or an emulator itself must import it too, and an emulator also needs `-no-audio`: `python3 -I tools/dev/test_silent.py` fails without them.

`python3 tests/integration/browser_silence.py webkit chromium firefox` tries it for real, without using the computer's sound. It plays a clip in each browser with a stand-in for the sound server that must hear from none of them, then starts WebKit without the silence to show that the stand-in would notice.

### A full graphics card

With the card's memory full, WebKit's page crashes while it sets up WebGL. One phone emulator can hold 5.6 of 8 GB. Before its first Chromium or WebKit, a check therefore asks `nvidia-smi` for the free memory and waits up to 5 minutes for 2 GB ([`tools/dev/graphics_room.py`](../../tools/dev/graphics_room.py)). If the card stays full, the check says so, names the program that holds the most, and ends with code 77: it tested nothing, so it is named as not run, and the main gate fails. Without `nvidia-smi` nothing changes.

### WebKit on Linux without a graphics card

With a screen reader's tree on, which every browser check turns on, Flutter covers the window with an invisible layer and hides it with `filter: opacity(0%)`. WebKit works that filter out again for each change on the page. With a graphics card that can't be noticed. Without one, one blink of the text cursor held the page for 1.9 to 2.6 seconds at 1280 by 800 and double density, against 0.06 to 0.16 seconds with the same layer made transparent instead. **Continue** on "Create your account" shows a turning ring while it waits, so each frame asked for the next slow one, and the button could stay grey for 45 seconds after the server had answered. No frame was lost: the page had asked for 33 frames in 215 seconds and all 33 were drawn.

`web_reader/flutter_bootstrap.js` therefore uses `opacity: 0` in WebKit under Linux. With software drawing the setup check then passed in 5 of 5 runs, with 12 to 19 seconds on the page. Without the change it hadn't finished after 170. Safari keeps Flutter's filter, which hides sliders on iOS. It showed no such wait in the iOS 27.2 simulator on December 27, 2026: "Create your account" went on in 12 of 12 runs on an iPhone 17 and in 11 of 12 on an 11-inch iPad Pro, where the first run never reported back. On the iPad an invitation was then made in 10 runs. In the other one the script that pressed the buttons didn't find **Make an invitation**. `reader_canvas.test.mjs` checks which browsers get the change.

To draw without the card on a computer that has one, start the check with `LIBGL_ALWAYS_SOFTWARE=1` and `__EGL_VENDOR_LIBRARY_FILENAMES` set to Mesa's `50_mesa.json`. The first one alone doesn't take NVIDIA's driver out of use.

To start both browsers on NixOS, name each program and leave their options to the check:

```bash
export CHROME_BIN="$(command -v chromium)"
export WEBKIT_BIN="$(nix build --no-link --print-out-paths nixpkgs#playwright-driver.passthru.components.webkit)/pw_run.sh"
python tests/integration/flutter_reader.py
```

The output must say `browser: webkit` and its version. If WebKit stops with `Unknown option --use-gl=angle`, the Python environment has a `sitecustomize.py` that adds Chromium's graphics options to every browser. Those options belong to Chromium only: add them there when `browser_type.name` is `chromium`, or use an environment without that file.

`tests/integration/flutter_films.py PLUGIN PICTURES` plays a made-up film with subtitles inside it and in a file beside it, minimizes it and checks that it never stops, seeks, and goes on with it in the other browser: from Chromium to WebKit at phone size and back in a desktop window. `PLUGIN` is a Video Files package that `plugins/draft/allowed.sha256` lists. WebKit on NixOS stops at the first film or sound because it doesn't find its decoders. The reader tries four tiny recordings when it opens, to learn which formats the device plays, so every check of the reader in this WebKit needs them, not only films: without them the page hangs a few seconds after it opens, and a check only says that a button never came. Name the plugin folders of the GStreamer version it is linked to, from the same nixpkgs:

```bash
folders=
for part in gstreamer.out gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav; do
  folders="$folders:$(nix build --no-link --print-out-paths "nixpkgs#gst_all_1.$part")/lib/gstreamer-1.0"
done
export GST_PLUGIN_SYSTEM_PATH_1_0="${folders#:}"
```

`tests/integration/flutter_stays_drawn.py` starts the release reader in Chromium and WebKit at phone size and leaves it alone for 15 seconds. It fails if Home, Library, a book's page, its menu, a page of the book or a turned page is one flat colour.

Enable worker rendering for other supported browsers on the private HTTPS host. Scope isolation to the reader and its worker assets. In Caddy, place the following inside the authorized route before proxying, adjusting the public path if needed.

```caddyfile
header /preview/reader/* {
    Cross-Origin-Opener-Policy same-origin
    Cross-Origin-Embedder-Policy require-corp
}
```

Keep the reader, API and authenticated covers on the same origin. Check `crossOriginIsolated`, the loaded engine and the network transfer after reopening. A first frame precedes offline installation. The worker caches integrity-checked public assets for the selected renderer. When resource timing is unavailable it keeps both variants. Each online navigation checks the HTML release marker. Fixed script and module names revalidate with ETags. The server serves precompressed versions of large scripts, manifests, fonts and Wasm modules. Keep engine names revalidating across SDK changes.

Run `tests/integration/flutter_startup.py --engine webkit` to check compressed and uncompressed delivery. Use `tests/integration/flutter_shell_update.py` for updates and rollback between web releases. Check `tests/integration/flutter_history.py` on both targets since JavaScript history entries can become floating point numbers in Dart Wasm.

After `tools/dev/flutter-reader`, run `python3 -I tests/integration/browser_startup.py` with Playwright WebKit and repeat with `--chromium`. Set `CHROME_BIN` to the system Chromium executable on a host without headless WebGL 2.

The Flutter host uses the existing light, dark and contrast preferences while it loads. It respects reduced motion. The recovery dialog covers missing WebAssembly, a lost graphics context and failed downloads of the guard, bootstrap or main script. A slow load can complete while the reader waits. A failed load requires an explicit retry. The test checks accessible focus, saved storage and painted pixels at phone sizes. An unrelated error after startup must leave the active book alone.

After changing the opening's page or its clock, run `tests/integration/opening_page.py` and `tests/integration/opening_memory.py` in both engines. The first checks what the page says, shows and may reach. The second checks which standstills make the next visit leave out the scene. Neither needs a build.

## First use and reading modes

The browser, phones and tablets read `welcomed`, `mode`, `reader.way` and `reader.textScale` in the device store. Setup offers Page, Focus and Listen, three appearances and four text sizes. Paired TV sessions skip first use. The same choices are available under Settings → Reading.

Opening a book normally prefers the reader’s previous mode for that book (`reader.mode.<reader>.<book>`). A passage link opens the page at the requested passage. Play remains explicit. Browser tests exercise resuming Focus and Listen, including a late speech event. The Android phone check seeds reading preferences before the first launch and checks that they persist.

### Keeping the screen on

An open book page keeps the screen on until ten minutes pass without a touch or a page turn. The device's own timer takes over then, and the next touch starts the ten minutes again. Focus keeps it on for as long as it plays, however long nobody touches it. The countdown and the move into the next chapter count as playing. Paused, or stopped at a chapter end and waiting for a tap, it follows the page's ten minutes. A voice call that fills the screen keeps it on for as long as the call is live, so a refused or dropped call no longer counts. Listen counts only touches, because it moves through the text by itself. The screen may rest as soon as another page covers the book, the reader leaves it, the app lock appears or the app is no longer in front. A sheet over the page still counts as the page. There is no setting. On a TV a press of a key counts as a touch, and Listen keeps the screen on for as long as the voice speaks, so the screensaver waits until nothing plays and ten minutes have passed.

`domain/screen_rest.dart` holds the rule. `reader/awake.dart` collects what is on screen and tells `DeviceScreen` in `data/device_screen.dart` only when the answer changes. iPhone and iPad use `isIdleTimerDisabled`, Android uses `FLAG_KEEP_SCREEN_ON` and a browser uses a screen wake lock where it has one. The app lets go each time it starts, and so do both native bridges, so a hot restart leaves nothing behind. After a crash the system lets go, since each of these belongs to the running app, its window or the page. The iPhone bridge also lets go by itself in the background.

The cost is a lit screen, usually the largest use of power while reading. A phone left on a book page stays lit for up to ten minutes, and then for the device's own timer. Focus stays lit while it plays, which ends by itself at a chapter that waits for the reader or at the end of the book. A phone left in a live full-screen call stays lit until the call ends, someone leaves it or the battery runs out. Nothing is held in the background. The code adds one timer and no polling. The effect on battery life has not been measured.

`test/screen_awake_test.dart` checks each rule with a stand-in for `DeviceScreen`. `python3 tests/integration/flutter_screen.py` checks the real wake lock in Chromium: held on the page, released while hidden and after Back, taken again on return, and a page that opens normally without the feature. Whether a phone really stays lit needs a phone.

## Library and Home

Home keeps the server’s featured book centered. Resume opens the last reading mode and Details opens the book. Continue reading and Recently added have their own cover rails. A saved shelf order wins over the default order. A portrait phone has its own Home: the open book, the next book in a series, short books, a marked passage and the week’s reading. A section with nothing to show is left out. Its Catch up place stays empty until the catch-up card (#385). Until then Recap, Who’s who and quizzes start from the message box in Chats, and due cards from the Notebook. Search and the reader's picture sit above the cover on phones. The picture opens Settings, which holds Inbox. Turn on the mobile resume strip in Personalize if you want it in the library. Tablets and wider displays keep the tab bar at the top. On TV, Down from the selected Home tab goes to the primary reading action. Down from the selected Notebook tab reaches Highlights.

Settings → Personalize uses the existing device-local `appearance.v1` object. The navigation options control the initial tab, labels, order, Series and Authors, the mobile resume strip and the Chat shortcut. Reordering keeps hidden destinations in place. A change preserves unrelated player and Notebook fields. No part of this device preference belongs in a server update.

Run `python3 tests/integration/flutter_motion.py` after building the browser reader. It times Home, Library, a book and the notes from synthetic input at phone, tablet and web sizes. Keep captures out of Git. Check the TV layout separately with the Android TV emulator, since an ordinary browser at TV resolution still displays the web reader.

Home saves its shape on the device as `home.shape`: whether it had a featured book, whether it showed Catch up (never on a portrait phone), and how many shelves up to three. It holds no titles, and signing out clears it. A portrait phone draws that outline while a slow start loads. The blocks wait a fifth of a second, so a fast start shows only the title. A start with no saved shape shows the app’s name. An empty library offers an administrator Add books, which opens the library settings. `test/home_start_test.dart` covers these.

A portrait phone opens Library on a list of ways to browse. Books, Series, Authors and each filter are pages with their own title and back button, and one button on Books holds the filters and the order. Search opens on recent searches, then suggestions from the reader’s own books. Recent searches stay on the device for one reader and are cleared by Clear, by another reader or by signing out. A book without a cover gets a cloth cover colored from its title. On a book’s page the cover, description and chapters scroll as one page. Chapters before the current one sit behind a row that opens them.

Other layouts of Library use a cover grid. Sort and Search remain visible. More filters opens reading status, counts, saved items, lists, shelves, series and authors as available. Series and Authors retain their search state across width changes. A book’s progress has its own accessibility node so the cover remains a button. The app requests display-sized decodes for covers and a smaller image for the ambient background. The request to Kavita still uses the existing authorized cover route. The public shell contains no book images.

Run `python3 tests/integration/flutter_large_library.py` to scroll a library of 20,000 synthetic books and check that Back returns to the same covers. `flutter_scroll_place.py` checks the place kept while a book is read by scrolling.

Library’s filters open Shelves and Lists. Use a book’s actions to change its membership. Collections and smart shelves use the reader’s server, while reading lists use the connected library. The client keeps opaque provider IDs intact. A shared TV can browse and arrange Up next. Personal devices manage collection contents, smart rules and sharing. Shared collections stay read-only for other readers.

Settings → Personalize → Home reads and writes the existing device key `home.rows`. A leading themed row follows the reading rows. A reader’s own rows follow Up next, or precede Recently added when Up next is hidden. Settings → Reading uses `reader.wpm` for times and smart shelf filtering. Focus speed and speech rate remain independent.

Run `python3 tests/integration/flutter_shelves.py` with the release browser build and packaged server for a round trip through smart shelf creation, filtering, editing and deletion. Flutter tests cover all display presets, ordering, paired restrictions and list request formats. The synthetic library does not establish write compatibility with a live Kavita account.

### Book details

Details keeps the cover centered and places the summary, author and available series on the same page. The title sits below the cover on a portrait phone and beside it on large screens. Choosing Notebook or Details on a phone collapses the header. The chapter rail opens at the current chapter and includes every numbered chapter. Front matter counts toward progress. Listen opens paused and leaves the saved mode unchanged. A paired TV shows a book guide when available. Borrowed books cannot be downloaded.

The browser speech test checks the temporary Listen shortcut separately from changing the saved reading mode.

## Finishing a chapter or book

On TV, the last page of a chapter has the completion and Look back controls. Everywhere else the chapter simply ends, turning past it asks the server to count it, and only the end of the book has a page with Finish the book. Only the server can credit a chapter. A seek never establishes coverage. Focus and Listen submit observed reading separately from the last saved position. Opening a chapter review requests the current reader’s moments from the server. Saving a moment retains its source and retries use the same note ID. Recap, Quiz and passage questions open a draft only when Intelligence is available.

`#/finished/<book>` reads an existing mark. Only explicit finish actions write it. Run `python3 tests/integration/flutter_finish.py` for the release browser checks, including a rating, read-only reload and a landscape review with the action footer still visible. The widget suite also exercises a rejected completion, a paired display and an account without Intelligence.

## Chats

The Chats tab opens the composer with the current chat. **All chats** opens the list, which stays beside the chat where the window has room for both. A book in progress can appear as a suggestion. Selecting it adds the book and checkpoint to the draft. Catch me up and Who’s who prepare editable questions with that scope. Sending is a separate action. Removing the book keeps the draft. Chats groups saved conversations by pin and date. The paired display uses its remote and on-screen keyboard. Opening a reader link never submits a question.

Ask in the reader opens the book's chat ([inside a book](#inside-a-book)). A window at least 1000 logical pixels wide keeps the chat beside the page, and one of 1500 or more keeps both pages of a spread as well. A narrower window opens it over the page. The draft stays with the chat when the window changes size. TV has a Talk page of its own.

The web selection footer exposes the same actions as the native text toolbar. Highlight uses the current UTF-16 range, capped at 4,000 complete code units. An overlapping saved annotation reopens in the editor. Ask waits for input, while Explain submits the existing fixed question after the normal account and terms checks. Only the first message carries the selection. Reader links, plain Ask and reopening a chat do not submit.

Run `tests/integration/flutter_pane.py` against the release reader for the draft and highlight round trip. It rejects any AI write. It opens the chat from a selection on a phone, and beside the page on a wide screen. `test/book_chat_test.dart` uses synthetic models to follow each way into the phone chat and voice and back to the same line. The disposable Android upgrade check exercises the panel and system Back before the reading mode checks.

The per-session activity feed follows the existing newline-delimited task endpoint. A reconnect refreshes the list before reopening the stream, backing off from one second to 30 seconds. A signed-out or unsupported account stops the loop. The stream, partial answers and latest 50 completed tasks are discarded with the session. A thread opened during an answer merges saved turns with concurrent events by ID. Retries of interrupted sends use the same operation ID when the question, model and context are unchanged.

Run `tests/integration/flutter_chats.py` to pin, reopen, reload, observe a title changed from another session, unpin and remove one synthetic thread. The browser only permits PATCH and DELETE on that thread. `test/reader_feed_test.dart` uses synthetic events for answers, citations, task labels and reconnection. `test/reader_chats_test.dart` exercises the composer and existing message payloads at the 12 reference sizes with synthetic responses.

### The phone chat

Phones, tablets and browser windows of every width share this chat. TV has its own. `newChatOn` in `lib/reader/composer/switch.dart` decides.

| Part | Where | What it does |
| --- | --- | --- |
| Composer | `lib/reader/composer/composer.dart` | One field with +, `/` actions, `@` models, removable context, long pastes as attachments, dictation and one button that is Talk, Send or Stop |
| Bottom bar | `lib/reader/composer/dock.dart` | In a chat, either the composer or the tabs are open and the other is a small round button. Scrolling to older messages opens the tabs. Any tab is two taps away. With the tabs open, the mini player sits above them and folds between them as on Home. |
| Chats page | `lib/reader/chats` | Saved chats grouped by book, search, a page for each book and the way back into a chat |
| Model picker | `lib/reader/composer/model_picker.dart` | Real model names by account, last used first |
| Drafts | `lib/data/chat_drafts.dart`, `lib/domain/chat_attachment.dart` | A draft and its attachments for each chat, on this device |
| Live talk | `lib/reader/live` | The call around `Conversation` |

#### Inside a book

Ask, Explain, a word's meaning, X-Ray's questions, Talk, Focus and Listen all open the same chat and live call as the Chats tab. The chat slides over the page and Back returns to it.

- **Way in.** `askHere` in `reading_page.dart` is the only one. `askInBook` in `lib/reader/composer/book_chat.dart` finds it from a sheet such as X-Ray. `OpenBook` in `open_book.dart` hands the chat and the call the page's book, position and voice actions.
- **What goes along.** The book and the furthest point read. From a selection, also the passage, shown above the message box. The server still decides what may be read, and refuses private books.
- **The place.** The page stays underneath and nothing moves it. Reading aloud and Focus pause for the chat or the call. Only the reader starts sound again: after the chat, Listen and Focus wait at the same word with Play in view, and one press goes on. After a call, a notice also offers **Keep listening**. On TV, Contents, More and Themes open beside Listen without pausing it, and pause Focus. Closing them never starts a paused book. Find, a note, the printed pages and a look back pause it first. `test/stays_paused_test.dart` checks this on a phone, a tablet, the web and TV. The call started from Explain is checked on all but TV, which has neither: there it checks an answer from Ask.
- **One voice at a time.** Listen and a call never sound together. `SoundFloor` in `lib/reader/voice/sound_floor.dart` holds whichever started last and pauses the other. Playing Listen, from the page, the mini player or the lock screen, turns off the microphone and voice of a call resting in the corner. The call stays connected, and tapping it pauses Listen and goes on. `test/listen_and_call_test.dart` checks both directions.
- **Unsent words.** They wait with the chat, so the next Ask in the same book shows them again.
- **One call.** A call started here goes on after its screen is minimized. The page keeps a small orb that returns to it.

Only TV still opens `AskPage`, from the questions of a chapter's Look back. `tool/layers.dart` lists the only files that may open it, and an assertion in debug builds fails if another screen does.

#### The Chats page

`ChatRooms` holds what the page shows and `ChatStage` moves between the list, a book's page and the open chat. `PaneStack` in `lib/ui` does the sliding, the edge swipes and the covers and titles that belong to two pages at once.

- **Player.** The bar above the tabs is always the book being read, from the same `shelfPlayer` and `ScrollingPhoneBar` as the other tabs. `ChatDesk.fold` carries how far it has folded, so the round button beside it can take the place Search has elsewhere. Nothing else belongs in that bar.
- **Thinking.** `lib/reader/thinking` shows what a model does before it answers ([#218](https://github.com/StevenBuglione/wordperch/issues/218)). One quiet line waits above the answer, opens in place and stays as "Thought for 10 s · Read 3 chapters". The rules are in `lib/domain/thinking.dart`: `ThinkingLog` collects the live events, `Thinking.saved` reads a stored answer, and `ThinkingPace` holds each thing in the line long enough to read. The server decides what may be shown. The app adds nothing and hides nothing. `words.dart` puts the server's step labels in the reader's language and shows a label it doesn't know as sent, so add a phrase there when the server gets a new step. With no thinking and no steps, the line has nothing to open and the answer takes its place. A TV shows no thinking. `one_line.dart` gives it the step that runs now, or that the answer waits its turn.
- **Place in a chat.** `ChatPlace` in `lib/reader/composer/place.dart` keeps the page where the reader left it. A new question starts at the top. While the reader is scrolled up, or has opened the thinking of an answer, growth below doesn't move the page. The events carry no history, so after a lost connection the app stops adding to an answer it has only part of and shows the whole answer when it is saved.
- **Write button.** `lib/reader/composer/write_button.dart` is the round button beside the tabs. It goes back to the chat just left when that chat has unsent text, then to an unsent new chat, then to an empty one. During a call it shows the voice and returns to the call.
- **Swipe.** A swipe from the trailing edge brings back the chat just left, with or without text. Android can claim that edge for its own Back, so the write button and the row have to be enough without it.
- **Opening.** The Chats tab always shows the composer with the chat left open, from another tab and from the list or a book's page. Unsent text stays. **All chats** in the chat opens the list, and a link to `chats` still opens it. `composeChat` in `workspace.dart` decides.
- **Few books, many chats.** With three groups or fewer, each book shows its two next chats beside the cover before the "44 more" line. The first book keeps the large cover even when the newest chat is about no book.
- **Chats about no book.** They share one group named "Not about a book", with the newest four in full and the rest behind "13 more", which unfolds in place.
- **Color.** `ChatsLight` takes the first of the leading books that has a picture, then the book being read, so a missing cover doesn't leave the page plain.
- **One chat for each book.** `ChatGroup.face` in `lib/domain/chat_shelf.dart` picks it: an unsent draft first, then a new answer, then the newest chat. Other pinned chats keep a one-line row. The rest sit behind "2 more", which says when a draft or a new answer is among them. It opens the book's page, or unfolds in place for chats about several books or none.
- **Previews.** `gist` ends a preview after a whole sentence when one fits.
- **Drafts.** Every chat keeps its text, cursor, attachments and scroll position on the device. An unsent new chat is a row in its book's group, marked Draft. The Chats tab and the chat inside a book share one set of drafts, so words changed or sent in one are the same in the other.
- **Delete.** A deleted chat waits six seconds for Undo before the server hears about it.
- **Sources.** An answer that used an earlier chat links to it. The link loses its action when that chat is deleted.
- **Days.** A conversation names the day only where it changes.

A book's page, What WordPerch remembers and projects show sample data in the preview only. `BookSpaces` in `lib/reader/chats/memory.dart` is the interface a real source has to implement.

`LiveTalk` in `lib/reader/live/talk.dart` owns a call. It opens a `Conversation` at the reader's place, reads `Conversation.state` and acts through its methods. Talk counts as Speak, so the microphone opens when the connection is ready. The privacy rules in [Talk about this passage](#talk-about-this-passage) hold: a voice that needs consent asks before anything is sent, a lost connection waits for Try again, and the microphone stays closed after the app has been in the background. Minimizing keeps the call on. The Talk button, the round button beside the tabs or the mini player then shows it, and a small orb does where none of them is on screen. Reading aloud pauses for a call and continues after it.

The call screen is `LiveArea` for the answer and `LiveControls` for the orb. Starting a call turns the button that was pressed into the orb: it grows and travels to the middle while the page behind it fades, and leaving the screen sends it back. The first call opens the controls once the orb has settled. The orb waits large in the middle until there is something to show, then moves to the bottom right corner. It is 52 points wide there and in the open panel, with a 64 point touch area, and at most 176 in the middle. Below 64 points the shader draws broader folds and a slightly stronger glow, so the movement still reads. A tap grows it into the panel with Mute, Type, Captions, End, the voice and Keep reading. Nothing is drawn behind the orb or the panel, and spoken words scroll under them to the bottom edge. The panel folds after four seconds without a touch, but stays open for a problem or a screen reader. `LiveMotion` turns the two sound levels into light and movement, and `shaders/orb.frag` draws them through `lib/ui/orb_light.dart` in [the voice's colors](../v2.0/platform/voice-agents.md#a-color-for-every-voice). The backdrop keeps the book's. The orb always turns while the call is on. It stops when the microphone is off and keeps only slow light with reduced motion.

Run `lib/chat_preview.dart` to review it. The `heavy` states hold 65 chats, 47 of them about one book. Add `start=home&history=heavy` to begin on Home and tap the tab as a reader does, and `late` for a cover that takes six seconds. The preview is a simulation with invented books: `lib/studio/chat_preview` answers chat requests, plays a scripted conversation through the real `Conversation`, and never opens a microphone or makes a sound. It shows how the design looks and feels, not that a service works. Its list of states covers failures that are hard to cause. Add `?frame=1&theme=paper&scale=2&w=360&h=800&motion=reduced` to a capture, or `cover=white`, `black`, `yellow`, `red`, `neon` or `grey` to check colors against a different book.

```bash
flutter run -d web-server --target=lib/chat_preview.dart
```

The states that start with Thinking replay a scripted model from `lib/studio/chat_preview/thinking` through the same events a server sends, so they show the real chat and call screens. A capture can name a moment: `wpPreview('think-thinking:7600:open')` stops at 7.6 seconds with the thinking open. The states are `think-thinking`, `think-refused`, `think-summary`, `think-steps`, `think-stopped`, `think-failed`, `think-card`, `think-voice` and `think-picture`. `think-card` is a typed answer with its steps, words and a picture. Add `:wait` to send the question yourself and `:lead` for a chat that already has an answer. The preview opens as a phone. Add `view=tablet`, `view=web` or `view=tv` for the other layouts. A TV names each step in one line and shows no thinking.

Three things need work outside the app before they are real. Photos and files need an upload in the chat API, so the app doesn't offer them. The thinking level needs a field in the AI model choice, so it stays hidden. The server keeps no voice conversation, so ending a call only adds it to the chat in the preview.

### Original Ask links

The book-specific `#/ask/<book>` route is separate from saved threads. Without an ID, use the featured book only if it has reading progress, then the first book in Continue Reading. Open the library when there is no reading context. A question supplied in a URL remains an unsent draft and is left out of the public history entry. This differs from the older automatic submission of arbitrary link text.

The route opens a new chat with the book attached. Recaps, quizzes, charts and tables are answers in that chat, written by the chosen model. Without an AI account, the chat says that recaps, quizzes and answers need one and offers to connect it. Nothing built in stands in for them. Notes, highlights and review cards work without an account.

### System speech prompt and TV notes

The existing browser and Android one-shot speech prompt is independent of provider voice. The message box shows the mic on supported devices: Android, and browsers that can recognize speech. The iPhone app has no mic of its own, so its readers use the one on the keyboard. A browser asks once before the first use, because its maker turns the words into text. What was heard goes into the box, and only Send asks it. On a phone, Done ends the listening and keeps what was said. Cancel or leaving the page drops it. A denial or a late event changes nothing. TV search accepts the same one-shot system input. A paired display can dictate a note, review it and choose Save note or Finish on my phone. Without recognition the handoff is still available. A retry reuses the original note ID.

`tests/integration/flutter_dictation.py` supplies synthetic browser recognition events and does not open a microphone. It covers Chats, a book's chat and the reading page on a phone, and a book's chat on a wide screen. `test/tv_dictation_test.dart` exercises saving, retry, Back during delivery, cancelling, handoff and the unavailable state. Physical system recognizers and acoustic quality need device testing.

## Talk about this passage

Talk opens the [live call](#inside-a-book) on every screen but TV, which has its own.

The reader checks the server’s voice availability when an eligible reader opens a book. A paired TV, an offline book and a reader without Ask have no Talk action. Opening Talk connects to the same WordPerch origin. The opening frame contains the book ID, chapter link, visible UTF-16 offset and reply mode. The server resolves the passage. No provider credential crosses this socket.

Only Speak requests microphone access. The microphone then stays open until Mute, End, leaving, the background or a lost connection, and the reader can talk over an answer. The reader can type if microphone access is denied. A lost connection needs an explicit reconnect, and the microphone stays closed until the next Speak. Leaving the sheet stops the audio. What was said is already [saved in the reader's chat](../v2.0/platform/voice-agents.md#the-words-are-saved-in-the-chat) when the server saves talks, and is discarded otherwise. Audio is in-memory mono PCM16 at 24 kHz. With a server that has no live conversations, Speak opens one window of eight seconds and waiting for an answer expires after twenty.

`Conversation` in `lib/reader/voice/conversation.dart` holds the session. A screen reads `Conversation.state`. See [a live conversation](../v2.0/platform/voice-agents.md#a-live-conversation) for its fields and the messages.

Run `tests/integration/flutter_voice.py` against the isolated release build. It checks the panel at two tablet sizes. The browser check uses an intercepted WordPerch socket and synthetic Web Audio input and output. A second run uses Chromium's own capture and playback with a tone in place of the microphone. The Flutter tests cover the state transitions, all display presets, and a loopback native WebSocket upgrade with synthetic cookies. These checks do not establish real hardware audio quality or qualify a provider.

## Activity and book privacy

The signed-in reader’s activity stream drives the badge in navigation or on phone Home and Chats. Preview tasks do not light it. Opening and dismissing Activity acknowledges finished work for this session. The panel offers only actions the task supports. A shared display uses its own cancellation route and cannot change private settings.

Book actions → Keep this book private, or Models and privacy in the source menu of a note's explanation, blocks personal AI for that book. Restoring personal access requires confirmation. The switch checks the exact returned revision and decision. After a conflict or an interrupted save it reads the server again without repeating the write. A changed reader stops the flow.

Run `tests/integration/flutter_activity.py` with the release build. A synthetic refused task opens the book menu. Both browsers verify cancellation, confirmation and restoration. The widget tests exercise the twelve layouts, TV focus, Stop, revision mismatches and a changed reader.

## Provider accounts

Open Settings → Intelligence or connect from the chat model menu. The server supplies available providers and sign-in methods. A paired screen can request a phone link. Only the signed-in reader can redeem it, submit a code or disconnect an account. The browser removes the reference from the address before showing the confirmation. Closing a pending sign-in cancels its flow, including when the initial response arrives late.

Run `tests/integration/flutter_accounts.py` against the release build. It reads a real empty catalog from the temporary server, then uses a browser double for one-time handoff and cancellation. Service workers are blocked in this check so interception also covers repeat visits in WebKit. The offline suite runs with service workers enabled. `test/reader_accounts_test.dart` exercises connection methods and paired screen restrictions. These checks do not qualify any live provider.

## Model selection and free models

The chat composer loads the signed-in reader’s catalog. Search matches all words across each account label, model name, identifier and description. The menu preserves the current model when a section collapses. The phone and web can edit favorites. A paired TV lands on the current model and can change the choice for that chat. A missing account or model requires an explicit new choice before sending.

The phone link at `/reader/?terms=openrouter` opens the disclosure. Only explicit acceptance writes the latest reader settings with the current revision. The TV observes that decision and stops polling on dismissal. Run `tests/integration/flutter_model_menu.py` against the local release build for cancellation, acceptance and reload. The Flutter tests use a synthetic catalog across all 12 sizes. These checks send no provider requests.

## Reading model preferences and spending

The default and Automatic stay on eligible server models. Personal accounts apply to specific reading tasks. By feature changes one override. Use for all changes the tasks the key is permitted to serve. A setting update carries the revision the reader saw. A failed write reloads the choices for review. The Explain guide uses only the same comparable test pack, thresholds and tie rules as the server.

OpenRouter’s free terms and the approval for a metered key are separate. The settings sheet shows recipients, data handling and the payer before approval. Costs and limits remain integer millionths on the wire. OpenAI key accounts link to their external limits. A paired display gets no consent controls.

Run `tests/integration/flutter_spending.py` with the release build. Only the synthetic account list is substituted. The temporary server receives the free-only preference and handles consent, changing a limit and withdrawing. No key or model request is involved. The test checks that the switch and consent row have disjoint accessibility bounds. `test/reader_spending_test.dart` covers the twelve reference sizes, model eligibility, conflicting writes, custom limits and unmetered providers.

## Usage and receipts

For a generated recap or explanation, About this answer pauses narration and opens that operation’s receipt. The action is hidden for sources alone, paired displays and TV. The receipt shows a substituted model when reported. Checking, marking and undoing use only the signed-in reader’s usage route. Back returns to the same paragraph.

Run `tests/integration/flutter_receipt.py` for a synthetic cached answer in both release browsers, `flutter_study.py` for the source-only path and `flutter_usage.py` for receipt changes on the server.

On a phone, **Settings → AI activity** lists running, waiting and recent AI work from the task feed. A refused request the reader can fix, or a signed-out account, stays under **Needs you** until a later answer in the same chat. Until the page has been opened, it also counts in the dot on the reader’s picture and in the row’s badge. The page can stop a request, open its chat, fix what stopped it and open **Requests and costs**. Wider screens and TV keep the activity button beside the picture.

**Requests and costs** (Settings → Intelligence → **Recent activity** on wider screens) reads the signed-in reader’s own requests. It keeps the result separate from the charge. The server can recheck a provider receipt. The client never resubmits the original question. A reader can record that an unknown request was not charged and undo the mark. Neither action changes a provider’s bill.

`tests/integration/flutter_usage.py` inserts one synthetic unconfirmed receipt in the temporary database. Both browser engines verify a read followed by just two writes for marking and undoing. `test/reader_usage_test.dart` checks the reference sizes, amount formatting, comparison links, five-second refresh for active requests and exclusion on paired displays.

## Study shortcuts and Notebook

Except on a portrait phone, Home reads the current book’s quiz progress without requesting an answer. A reader who taps a Catch up question opens a conversation with that book and the fixed question. The same account and model checks apply as in Chats. Saved recaps and explanations resolve from Notebook by book, note and revision. A changed or removed entry cannot silently open a different revision. See `test/catch_up_test.dart` for the twelve sizes.

The Notebook and passage editor bind the server’s existing Entry forms to Note, Reflection and Flashcard. Unknown fields, duplicate fields and partial forms fall back to the default fields. Switching from a note uses the first paragraph for the question or idea. The remaining text becomes the answer or reason. Switching back joins them with a blank line. Saved explanations and recaps retain their marker unless the reader turns it off. Lists and previews never show that marker or the `---` line between a question and its answer. `noteWords` in `domain/study_entry.dart` returns the question and answer, `noteText` joins them, and `notePiece` also closes the gaps between paragraphs so a short preview reaches the answer. Use one of these wherever a piece of a note appears. Revision history and conflict comparison show the exact text. The tag options come from the notebook or the open book. Mentions use only the people in that reader’s book-scoped X-Ray response.

The production editor stores plain text. Its AppFlowy keyboard commands preserve literal Markdown, paragraph breaks and inline tags. Rich formatting experiments remain in the archived Playground. When screen reader semantics are active the production editor uses native multiline fields. Run the Flutter tests in `annotation_input_test.dart` and `study_forms_test.dart` for composition, paste, format conversion, suggestions and save/reopen. The browser checks in `tests/integration/flutter_reader.py` and `tests/integration/flutter_notebook.py` exercise field selection, form switching and server writes.

On phones, tablets and the web, the editor covers the note. Practice and Explain belong to the saved note, so they wait until the editor closes. Rotating keeps an unsaved draft, and closing asks before discarding it. Practice uses the saved entry locally. Explain sends the saved note identifier to the server. The paired display uses the display routes. Study narration requests a device voice and never advances reading progress.

`data/study.dart` prepares one operation per action. A stream can reattach to the same running or completed operation once. Only an absent prepare route can select the older protocol. Restore, resume-only and comparisons cannot take that fallback. The ordinary automatic path accepts only a verified local model or sources. The comparison path checks the first answer, exact passages, recipient, billing and any required confirmation. The server checks the edition and reading boundaries. The client checks the snapshot structure, citations, text and quiz answers before presenting results.

Reading a citation leaves a one-hop return in memory. The client reloads the exact prepared operation using its identifiers before presenting the answer, evidence, paused narration or graded question again. Only a temporary upstream, reader or storage outage offers another restore. A failed restore never prepares another answer.

Run `tests/integration/flutter_study.py` after building the release reader. It opens a saved synthetic flashcard, types a draft, rotates, cancels closing and then discards the draft. It practices, explains and returns from citations in the explanation and graded quiz. It verifies both restore payloads and that the draft never reached a request or the saved note. `tests/integration/flutter_contract.py` checks source-only explanation, recap and restoration, plus quiz grading through the paired API. The 12-size widget checks in `test/study_interaction_test.dart` also mount the scoped recap directly. They do not establish production entry-point parity, physical TV navigation, installed speech support or live provider behavior.

Run `tests/integration/flutter_citation.py` and `tests/integration/flutter_evidence.py` with the same release build, a packaged server, Chromium and WebKit. Both scripts use isolated synthetic libraries. The first opens saved answers on a second device and checks that the existing checkpoint, notes and study state survive. The second checks that Recap asks for an AI account when none is connected, and that returning from Timeline and People in a note's Explain tab restores the passage, keyboard focus and paused word through window rotation. It uses a silent speech fixture and refuses a network-only voice. Opening a passage by itself must leave progress unchanged. A subsequent reading action still saves normally.

### Earlier servers

An existing saved Notebook passage can still use the original book explanation when both Study routes are absent. A prepared request, partial response, denial, timeout or restore failure cannot take that path. The app sends the fixed question and note ID. The draft stays in the editor.

The answer accepts only a closed set of component names and evidence layouts. Unknown arrangements fall back to summary and sources. TV sessions read through the display route and cannot save an answer. On a personal device, a repeated save for the same book, passage and text reuses the same annotation ID for the lifetime of the reader session.

Run `tests/integration/flutter_book_answer.py` with the release reader to exercise the original answer handler and return to an unsaved draft. `tests/integration/flutter_study.py` checks the current server path.

## Suggested changes

On a reader's device, a nonempty Notebook shows the server's suggested changes above the note list when there are any. The paired TV never requests this feed. Merge previews compare the originals vertically on a phone and side by side on a larger screen. A tag shows both versions. A filing change shows the source passage and destination chapter. These existing server suggestions are independent of the on-device tools for a selection of notes. They require no AI provider.

Accept and Accept all submit only the reviewed IDs. A failed request keeps its operation ID for a retry of the same set. Stale notes refresh the list for another review. Skipping dismisses a suggestion without revising any notes. Newly suggested merges require their own review, even when a batch just combined notes on the same passage.

Run `tests/integration/note_suggestions.py` with the release reader, packaged server and Playwright. It verifies the painted merge preview and Skip on phones and tablets in Chromium and WebKit. `tests/integration/flutter_suggestion_retry.py` discards a successful batch response and checks the second response, revisions, subsequent proposal, saved flashcard and provider usage.

## Notebook highlights

The Notes and Highlights switch selects the reader’s notebook or the server’s paged list of highlighted passages. The server filters by query, book, tag and time. Markdown and CSV export use the same filter and reader session. On a paired screen the client only calls display routes. A TV citation is private to the open page and must match the book, resource, UTF-16 offset and text. A changed passage is never matched by guessing a nearby offset.

Run `tests/integration/flutter_highlights.py` for both browser engines, and the disposable TV check below for D-pad selection, passage opening and Back. The native share sheets require device interaction.

## Device notifications

Alerts on this device is separate from the account’s choices for new books, X-Ray guides and administrator replies. Changing the route alone never opens a permission prompt. The reader asks on the switch gesture, observes the previous device ID and last notification time, and registers only for routes that reach this device. Opening a book holds alerts unless the reader chose otherwise. Outside quiet hours, the latest three fresh items may alert. A paired TV never registers.

The browser keeps the earlier worker’s Inbox target. Sign-out removes the server registration and browser subscription before clearing the session. A browser that never received permission skips subscription lookup. The local worker and offline shell stay under the existing reader origin.

Android restores the existing alarm identities, UnifiedPush keys and registration. The periodic job remains available without a distributor. iOS uses local reminders, background fetch and the existing conditional relay. The OS decides when to wake the client. Neither host requests notification permission during a wake. The background engine reads the protected session and checks the Inbox through the same API. A pending sign-out prevents that check. The foreground reader rereads the delivery cutoff before showing news. Sign-out cancels the local schedule and background work.

**Never wait for a system service on the iPhone's main thread.** iOS answers some calls only when another process has replied. Until then the thread stands still, and on the main thread the whole app stands still with it. On a new iOS 27.2 simulator the notification service never replied to a request to remove reminders, and Home stayed empty for as long as the app ran. The first request for the list of voices took about 100 seconds there. Reminders, the next background check, Face ID's availability and the list of voices are therefore asked for on queues of their own. Each queue is serial, so quick changes keep their order. `tools/dev/verify-ios-alerts`, on the Mac under its lock, checks both with a service that never answers and with iOS's own. `tools/dev/verify-ios-voice` checks the voices.

One such call stays on the main thread on purpose: turning the audio session on and off. Reading aloud, music and calls share that session, and each expects it in the state the one before left it. Moving it means giving all of them one shared order, which only a real iPhone can prove. Until then a stalled audio service can hold up the app.

**Declare a file type that iOS doesn't know.** The file window greys out what the app didn't ask for, and `file_picker` asks by Apple's type names. It leaves out an extension without one and says so only in its log. iOS 27.2 has no type for WOFF and WOFF2, so `UTImportedTypeDeclarations` in `Info.plist` names both. Books and plugins are asked for as any file, because an unknown kind gets a clear message afterwards.

The Android upgrade rehearsal inserts a new book into the disposable Inbox after sending the app to the background. It forces job 4701, checks the news notification and opens the Inbox. The iOS test injects a local silent notification into each simulator and waits for a new authenticated request. These rehearsals cannot establish delivery through a real distributor or APNs.

Run `tests/integration/flutter_alerts.py` against the browser release. The OS notification, subscription and delivery endpoints are synthetic. Account preferences use the disposable server. Run `test/reader_alerts_test.dart` from the Flutter suite for local days, reminder timing, permission refusal and sign-out during registration. Real push delivery requires separate device verification.

## Connected accounts

Settings → Connected accounts shows Kavita status for the active reader. The vault returns metadata. It never fills the password field. The server decides which slots accept a replacement and verifies Kavita account identity. Library removal requires confirmation and signs the reader out on all devices. Paired displays have a separate read-only endpoint.

An Intelligence credential can outlive its provider’s availability. Only credentials missing from both the provider list and its credential references appear separately. These entries support removal in personal settings. They never offer manual sign-in, key replacement or model selection. An older server without the vault route still shows its offered accounts.

Run `tests/integration/flutter_vault.py` only with its disposable fixture. Both browser engines cancel and replace a synthetic key, cancel removal, then remove the fixture connection and check a second session was revoked. The mock tests in `test/reader_vault_test.dart` cover all twelve display sizes, account mismatch, unoffered credentials and display restrictions.

## Library and server connections

Settings → Library and server groups linked libraries, OPDS passwords, reader-approved plugins, automations, personal MCP tokens and scoped API keys. The personal controls stay off TV. Readers without the Intelligence permission also lose both entrances to MCP tokens. These connect other apps to the reader’s library. They do not sign the reader into a personal AI provider.

The server supplies available libraries, plugins, destinations and event kinds. One-time credentials appear in a dismissible dialog, outside the saved list and navigation state. Script access starts at library read for 90 days. Agents start read-only. An explicit action can allow notes and bookmarks. The owner’s administrative keys stay on the separate administration surface.

Run `tests/integration/flutter_grants.py` for creation, change, refresh and revocation on fresh accounts in both release browsers. `tests/integration/flutter_automations.py` owns a temporary export directory, pauses a Markdown automation, posts a synthetic note, resumes it and checks both the file and the delivery receipt before deleting the automation. Flutter tests cover the other target forms, retry, plugin permission text and controls with doubles. Neither check sends to a real external receiver.

## Plugin views

The server's WebAssembly plugin host owns the approved code and all actions. Flutter renders the server’s view catalog on TV Home, on book details, under Library and server and in the chapter picker. It hides unknown nodes, omits external links on TV, and restores switches and choices if a write is refused. The paired client uses the server’s shared plugin-view routes, which accept a display session. No plugin is installed in the app.

Admin → Plugins → Install plugin picks a WebAssembly package (`.wasm`) and sends it as `application/wasm` ([#269](https://github.com/StevenBuglione/wordperch/issues/269)). Admin names each refusal: a JAR gets “Java plugins no longer run on WordPerch”, a server that answers 415 `expected_plugin_jar` because it only accepts Java plugins gets “Your server can’t install WebAssembly plugins yet”, and any other invalid package shows the server’s reason. `test/plugin_upload_test.dart` covers each refusal in English and Spanish.

Run `tests/integration/flutter_plugins.py` against the assembled release, with the permissionless view-lab fixture committed in `plugins/fixtures/view-lab`. It first uploads the `probe` component through Admin, and a synthetic `view-lab.jar` ZIP to check that a JAR is refused. It checks the `application/wasm` request and the message for each refusal; on the WebAssembly host it expects the component to wait for approval. It then installs and approves the view fixture on a disposable server only. It checks the reader slot, an unprivileged title, a settings counter after reload and the absence of rejected and owner-only entries. The Flutter tests exercise the remaining catalog shapes, nested endpoint paths, the TV remote and failed writes.

## Taking your data with you

The reader can export a ZIP, a Markdown folder or the existing JSON archive from Settings and Notebook. A notebook filtered to one unambiguous book can export just that book. The import picker passes the original ZIP or JSON bytes to the server, which owns duplicate detection and passage matching. The browser uses an explicit download link to keep WebKit from displaying the JSON in place of the reader. Paired screens cannot import, export, forget a book or delete an account.

`tests/integration/flutter_archive.py` uses a fresh server and synthetic reader. It checks all three formats, a malformed input, a ZIP restore after forgetting the book, two repeat imports, cancellation and deletion of the test profile. A second session must lose access. Never point the fixture at a reading installation. Native chooser checks and the separate personal-provider departure flow still need qualification.

## Lending and original files

Book actions uses the server’s loan state and household list. The borrower can renew once or give the book back. The lender can recall each loan. A paired display has no loan actions. The book page shows the owner and due date. Original files open with a short-lived single-use link. The client validates the route and reconstructs the address on the current server. Both manual and automatic offline downloads recheck the book’s detail because shelf summaries can omit the loan.

Run `tests/integration/flutter_loans.py` with the browser test environment. It uses two disposable accounts with disjoint libraries and a synthetic cover. A missing cover is a known server edge case. With this fixture serving JSON instead of an image, calling the cover endpoint on a borrowed book ended the loan as though the lender had lost access. This reproduces with the API alone. The Flutter port leaves the server unchanged.

## Letters of other scripts

Inter and Newsreader have Latin, and some Greek and Cyrillic. A phone or TV app takes any other letter from the system. In
the browser Flutter draws the text itself, and its engine asks for a small Noto file the first time a page needs a letter
it doesn't have. By default it asks Google. WordPerch's reader asks its own server, at `letters/<edition>/`
(`fontFallbackBaseUrl` in `web_reader/flutter_bootstrap.js`), and its content policy allows no other address.

- **What there is.** 712 files for about 140 scripts, 24 MB in the build. Japanese, Korean and Chinese come in 101 to 124
  pieces each, 11 to 46 KB in the middle, and every other script is one file, or a few. A page takes only the pieces its
  text needs, and opening the reader in English fetches none.
- **What there isn't.** About 3,500 very rare Chinese characters are only in fonts of several megabytes, which are left
  out, and emoji, whose only pinned font would cost about a megabyte for the first one on a page. Both stay boxes.
- **Kept.** The folder is named after its contents, so the server lets a browser keep each file for good. The service
  worker also keeps every file a page has needed, so a saved book in that script opens offline.
- **Where they come from.** `nix build .#reader-letters` cuts them from the Noto fonts of the pinned nixpkgs, which are
  under the SIL Open Font License (`letters/<edition>/OFL.txt`). `tools/dev/flutter-reader` adds them. Without Nix it
  says that they are missing, or takes a finished folder from `WORDPERCH_LETTERS`.
- **After a Flutter upgrade.** The engine's list of files changes with the SDK, and `tools/dev/flutter-reader` stops when
  it no longer matches. Run `tools/letters/table.py write FLUTTER_ROOT` and commit `tools/letters/table.txt`.

## Italics and code letters

Inter and Newsreader each have a true italic, and code is set in JetBrains Mono. `pubspec.yaml` lists all three, so phones
and TVs have them from the start. Their licences are on the open-source licences page (`lib/reader/licences.dart`).

A browser would download 1.6 MB more before its first page. `tool/late_letters.py` therefore takes the three out of the
built `FontManifest.json`, and `lib/data/late_letters.dart` brings them later.

- **When.** They download at the first idle moment after the opening, five seconds after it at the latest, or as soon as
  a chapter with italics opens.
- **Without a jump.** New letters lay the text out again. They join only while nothing moves and no slanted or code words
  are on screen (`lib/reader/letters_shown.dart`).
- **Slow connections.** A chapter's text and styles are asked for together and shown together. The text waits half a second
  at most for its styles and italics. After that the italics are slanted upright letters, and the true ones join with a
  chapter that has none, a chapter opened from Contents, or when the book closes.
- **Line height.** An italic or code word never moves its line. JetBrains Mono is taller than Inter, so `codeType` sets a
  lower line height for it. `test/letters_test.dart` checks each size in use.
- **Check.** `tests/integration/flutter_letters.py` watches them arrive in Chromium and WebKit, on a slow connection too.

A page break depends on these letters, so `BookPages` keeps the letters in the key of its saved page counts. The counts are
measured again when the letters change. A reading place is a position in the text, so it stays on the same word.

## Reader fonts

Settings → Reading → Your fonts manages the signed-in reader’s typefaces. The book’s Display menu applies the same family to that book. Flutter resolves the existing family and file IDs after a rename and uses Newsreader when the selected face is gone. Paired displays can read the linked account’s fonts, with no upload or local retention. Personal devices verify the byte count and digest before using a server or saved face.

Run `tests/integration/flutter_fonts.py` against the browser build with the same environment as `flutter_reader.py`. It uses the bundled Inter test input on an isolated server to exercise upload, selection, rename, reload and removal. The native file choosers still require hands-on checks.

## Browser navigation

The release entry point uses the existing `#/…` addresses. `data/location.dart` parses these addresses, `reader/navigation.dart` keeps browser history aligned with Navigator, and `reader/workspace_links.dart` looks up books and notes as the signed-in reader. Reader links, book details, search, authors, series, Notebook, drafts, note history, chats and device settings have destinations. Some parsed addresses still need their corresponding screens, including remote control, export and chapter debrief.

Run `python3 tests/integration/flutter_history.py` against the release bundle. It covers a returned sign-in error, a book link through sign-in, closing a reader panel with Back, moving backward and forward between pages, opening Notebook while a checkpoint is being saved, restoring it after reload and handling the original query-string form of search. Provider link and unlink use a synthetic response in `test/browser_navigation_test.dart`. The release check never contacts an identity provider.

## Setup and pairing

Native clients start at **Connect to your server**. Type a hostname or a complete HTTPS address. Only manual entry fills in an omitted HTTPS scheme. Stored addresses still require explicit transport validation. Phones and tablets focus the field on entry. On a TV press Down to focus it, then Select to edit. A fresh, credential-free client checks the server status and capabilities before creating any reader or display connection. Every wait there ends by itself: a request after 30 seconds, and reading or saving the address on the device after 20 (`Installations.patience`). The step then says what went wrong and can be tried again. On a TV, new or unconfigured installations show the browser setup address and QR code. Check again keeps the same address until setup is complete. Phones and tablets go straight into setup, and the address field also accepts the setup link the server prints. A manual connection resets the last reader marker without moving pending work to a new account.

Run `flutter test test/server_step_test.dart test/installation_test.dart` for the field and keyboard, unavailable setup, device layout, QR destination, public request boundaries and installation validation. The native step uses all twelve review dimensions for layout tests. The in-browser product keeps its own same-origin entry point.

Phones and installed apps use the four-step setup in `lib/reader/setup`. A wider browser uses the five-step wizard in `lib/reader/setup_page.dart`. Both share `SetupSession`. Open either at `/reader/#/setup`. Skipped steps remain available from administration. Reloading retains the step and drops the temporary Kavita key. `tool/phone_tasks.dart` lists every admin operation in the API and checks that phones can reach it. It fails on an operation no phone screen calls, a file picker or link that does nothing on phones, a browser-only condition in admin or setup code, and a button with an empty action. `test/phone_tasks_test.dart` runs it with the other Flutter tests and proves each failure on a planted example. The check reads source, so it can't tell whether a screen is laid out well or hidden by a size check. An exception needs a reason in that file. The sign-in wall fetches only public numbered showcase slots.

A TV requests its own code and keeps the exchange proof on the device. Scanning opens the browser on the same server and preserves the pending code for up to ten minutes across sign-in. The reader has to review and approve the TV by name. Replacing a code cancels the previous offer.

**A TV never deletes a saved pairing before the next one is safe.** Android can lose the key that locks the saved sign-in. The TV then asks to be paired again and needs a new storage with a new key. `TvVault` and `TvVaultBridge` make it beside the old one, write and read back the new pairing there, copy whatever the old one still gives, and only then switch and delete the old one. If Android stops the app on the way, the next start finishes the switch when the new pairing is there, and otherwise goes on with the old storage. A sign-out that was cut short stays a sign-out. Typing the server's address again renews nothing: the address is kept outside the locked storage and joins it with the next pairing. If the old storage still can't be read at the switch, other people paired on that TV have to pair again. `test/tv_vault_test.dart` stops the renewal at every step. `python3 tests/integration/flutter_tv_renewal.py` damages the key on an emulator and kills the app while it renews.

Use `python3 tests/integration/flutter_setup.py` and `python3 tests/integration/flutter_pair.py` after building the release web bundle and server. Both run on loopback in Chromium and WebKit with disposable data. The setup test covers the phone setup and the browser wizard. Add `--phone-only --screens DIR` to save a screenshot of each phone step at normal and double text size. The second test exercises a QR link directly. It does not measure camera readability.

### TV remote

The paired Flutter display uses the existing `display/now` route. It reports changes at most four times a second, refreshes an unchanged reading state every two seconds and refreshes Home every ten seconds. The server supplies the passage, checks the reader’s access and consumes pending commands. The display sends the anchor, never its own passage text. Page mode saves after a settled turn, and playback saves every ten seconds. A 30-second comparison offers the position on a later chapter or more than 400 UTF-16 units ahead.

Home shows an active TV. Open Remote from Devices or a live TV, or use Read on in a book’s actions. The remote follows the passage, turns pages, controls Focus and Listen, opens Ask with the book, saves an anchored note or opens the same book locally. A draft retains the passage on which it started even if playback advances. The TV never uses a reader-only endpoint.

`flutter_pair.py` checks the phone controls against a disposable display session. `flutter_native.py tv` verifies the other end with a disposable Android TV emulator, including an open command and both page directions.

## Browser administration

`reader/owner_page.dart` checks access before presenting the owner navigation. Its eleven destinations use the existing v2 routes. The server decides which operations the account may perform. Native readers and paired displays never ask for an owner session. A reader who is also signed in as owner can use the reader’s existing preparation permissions. Provider questions, operator-only controls and environment overrides come from the server's settings flow. Personal providers stay disabled for qualification.

Run `python3 tests/integration/flutter_owner.py` after building the release web bundle and packaged server. At 1440 and 402 points wide it opens every page of Your server and of Advanced as an owner who isn't signed in as a reader, changes one download permission, and opens an invitation in a separate guest context. It uses a temporary owner and synthetic reader on loopback. Other administration writes, including plugin approval and preparation requests, use test doubles. Do not use a household session for these tests.

Run `python3 tests/integration/flutter_settings_wide.py` the same way for Settings on wide screens. At 1440, 1194 and 834 points wide it opens every row and every page of Your server, goes back with Escape and with the browser, reloads pages by their address, searches by keyboard, closes the sheets, and connects a sample TV with its AI switch. It also checks that the offer to open Your server without a code shows only to a reader who has the admin open.

## Listen

The reader starts paused. Speech follows the current chapter in short ranges, using the existing voice and rate preferences. Android and Apple clients use platform channels to their system synthesizers. The browser uses Web Speech, and [asks before a voice that is made online](../v2.0/platform/reading-aloud.md#voices-on-the-device). Word events only advance the checkpoint for the active utterance. Canceled speech cannot advance the position.

On TV, Listen shares the Page and Focus controls. It centers the current sentence and keeps the current word highlighted when follow is enabled. While playing, the bar hides after 4.5 seconds of inactivity on the transport. Accessibility detail, a menu or the timeline keeps it visible. Up or Down restores the controls. Left and Right step one sentence during uninterrupted playback. The timeline previews ten seconds at the chosen rate. Select confirms the word and Back discards it. More opens voice, speed and sleep options. The TV emulator check uses the D-pad without starting device speech. The widget checks use synthetic speech events.

Run `python3 tests/integration/flutter_listen.py` against the release browser bundle. It replaces the speech engine with deterministic callbacks, pauses, injects a late event and checks the saved UTF-16 offset against the server. The Android phone check opens voice selection and keeps the Listen speed. Neither proves that speech is audible. Verify playback, interruptions and voice availability on real hardware before a release.

## Ebook layout

In Page mode the title and chapter stay above the text. Tap the page or use the reading-mode target on the chapter track for the shared controls. The outside 22% of each side turns a paged spread. The mode switch lists Focus, Listen and Page in that order. Drag the timeline to seek within this chapter. Tap it to check progress. More includes Find, the current bookmark and X-Ray when available. The regular library route can also open the book or Notebook after saving. A conflict or interrupted save keeps the existing choice of how to leave.

Use `python3 tests/integration/flutter_tablet.py` with the Flutter reader built. It turns and resizes a tablet window while a note is written, presses Tab and Escape on every main page, reads the buttons' names, and repeats the pages with large text and reduced motion. Use the separate display session for TV. `flutter_pane.py` substitutes a clipboard in the fixture page, verifies the selected word, then exercises the in-book conversation and a highlight. `flutter_markup.py` checks the footnote button separately from the passage and the progress indicator.

In Focus on phone, tablet and web, the mode switch and centered playback controls appear around a fixed recognition point. Tap the word or press Space to play or pause. Left and Right move by sentence within a chapter. The chapter track previews a word before seeking. Tap the speed to cycle through allowed values, drag it vertically to preview and release to commit, or swipe on the right edge to change speed during playback. Display controls the typeface, group size and theme. More controls speed, read-aloud and punctuation pauses. Speech uses the existing device speaker only during playback. Android touch exploration presents sentences.

Run `python3 tests/integration/flutter_focus.py` to start, stop and speed up Focus in Chromium and WebKit, at phone and tablet sizes, with plain clicks as a screen reader sends them. The TV has a separate remote layout. `focus_playback_test.dart` covers the source offsets of split words, timing, sentence limits, interrupted speech and reflow. Browser checks do not establish hardware or screen-reader parity.

On a paired TV the Page view keeps the title, chapter and a short hint above the reading surface. Left and Right move 85% of the viewport. The phone’s page commands use the same movement. Further forward at the end opens the chapter step. Back dismisses it without completing the chapter. Down or Select reveals the shared bar with Contents focused. A reader without Intelligence sees neither Ask nor X-Ray. Up selects the chapter rail and Up again reaches Display. More holds bookmarks, the note handoff and the route back to book details when available. Reader plugins load independently for the open chapter and appear below those actions. TV search for mentions starts in X-Ray. Opening the bar keeps the text in place and suspends page commands.

On Android TV, Focus opens paused on Play. Down during playback restores controls. Down again selects the chapter rail and briefly shows the chapter and book progress. Left or Right previews a 2.5% step. Select commits and Back cancels without moving the saved position. Down from the rail reaches Focus, Listen and Page. The remote can open More and Display, change speed and return to the previous control. During playback, the fixed word and bottom progress line remain. A changed speed appears for 1.5 seconds.

Run `python3 tests/integration/flutter_native.py tv` under the TV emulator lock with the emulator APK. The test pairs the TV and drives it with the remote only. In Focus it plays, pauses, looks one sentence ahead and goes back, then opens the printed page, and does the same in Listen. After each step it checks what the TV reports to the server. It also opens books from the Library and from Search, opens a highlight from the Notebook and ends by revoking the TV. Synthetic captures stay under the ignored native build directory.

When Focus reaches the end of a numbered chapter with another section ahead, Continue or ten seconds on the countdown opens the next section. Pause, Back, Look back and app interruption cancel the countdown. Only the server decides whether a chapter is complete. `tests/integration/flutter_focus.py` uses a temporary copy of the fixture book with numbered chapters to exercise this in Chromium and WebKit. The widget tests cover the countdown and interruptions on all twelve presets.

The reader uses the existing `reader.layout` and `reader.columns` preferences and their book overrides. Scroll is the default. Pages uses a single column below 980 logical pixels and can show two at or above that threshold, separated by 64 logical pixels. The paired TV keeps remote-driven pages. Layout changes remeasure text without rewriting the UTF-16 position. Scrolling stops at the end of the chapter.

Run `python3 tests/integration/flutter_layout.py` against the isolated release build. It drives the mouse wheel, switches to Pages, rotates the viewport, selects one column and returns to Scroll in Chromium and WebKit. The widget tests exercise all twelve presets and check the exact offsets on either side of the breakpoint. Browser rotation is a resize check. Physical gestures, large-book performance and assistive technologies still need device testing.

`python3 tests/integration/flutter_markup.py` opens the checked-in EPUB, Kobo EPUB, FB2 and zipped FB2 fixtures. It follows footnotes and checks the illustrations served with the edition. The same source spans drive Flutter text measurement and selection. Footnote markers, emphasis, headings, chapter openings and saved highlights retain their original UTF-16 positions. Image requests stay on the reader or paired-display route for the current edition. The Kindle fixtures contain headers only and are not readable books.

## Finding a passage and X-Ray

Run `python3 tests/integration/flutter_lookup.py` with the release browser build. The synthetic book repeats two names so the X-Ray index has enough mentions. The test checks that saving one person creates the original `#xray` annotation, then follows a search result and compares the new server checkpoint with the annotation anchor. The phone check also selects a word, reads a definition from the temporary dictionary and verifies the original offsets and `#word` note. The translation probe expects a missing-account response. No provider is needed.

`data/reader_lookup.dart` obtains reading reach before looking for text. Both matches and snippets stop at that limit. The paired display reads sections using its own session, without reader-manifest access. A checkpoint alone never extends confirmed reach. The separate catch-up action appears only if the server offers it. Opening a person never generates a description or sends a chat message. The explicit Describe action requires the server's offer. A stopped or superseded request cannot replace the active selection.

## Original pages and comics

Run `python3 tests/integration/flutter_pages.py` after the web and server builds. It serves the checked-in text PDF, scan, CBZ, CBR and CB7 through the same disposable server used for EPUB. The checks include selecting a title, verifying its stored quote and offsets, changing views partway through a chapter, restoring a saved place and revisiting a bookmark after a reload.

The server supplies page images, word boxes, series information and the mapping between printed pages and canonical text. Flutter uses zero-based page indexes internally. The HTTP page numbers start at one. Scans keep the page in progress and encode bookmark depth separately in ten-thousandths. Comic spreads keep the cover and wide artwork alone, and change visual order without changing checkpoint order. The local display settings use the existing per-series and per-book keys.

## Who owns each decision

| Boundary | Responsibility |
| --- | --- |
| Server | Authorization, SQLite migrations, accounts, Kavita access, canonical text and manifests, confirmed reading reach, revision checks and provider qualification |
| Dart domain | UTF-16 offsets, complete-character boundaries, reattaching places on an edition change, streaks, series gaps and shelf rules, tested against shared examples |
| Dart data | Scoped HTTP transport, conditional writes, catalog, content integrity, notes and progress. All paths and verbs derive from the checked-in v2 contract. A generated operation does not imply a complete feature. |
| Browser | Same-origin requests and HttpOnly session storage |
| Native | Origin-bound cookie store with an injected vault. The integration probe uses ephemeral memory. The native host uses flutter_secure_storage. Test transfer separately from a fresh sign-in. |
| Editor | AppFlowy Editor with WordPerch block builders. An annotation’s quoted passage, offsets, revision and text remain separate from structured Notebook documents. |

The client checks edition identity, contiguous block boundaries and the digest of each block before using the text. Saving a location and acknowledging what someone read are separate operations. A stale revision returns the other location to the caller. A retry of an uncertain save uses the original key. A reading writer acknowledges forward batches with an epoch, increasing sequence and operation UUID.

## Verify locally

The Flutter checks only need the current Flutter reader and server.

Use the pinned Flutter SDK from `tools/dev/flutter-review` on PATH, with the Rust server built and `WORDPERCH_RUST_SERVER` naming it for the server probe. From the repository root run

```sh
tools/dev/flutter-review check
./tools/verify fixture-parity
tools/dev/cargo build -p wordperch-server -p wordperch-content-helper
tools/dev/flutter-reader
python3 tests/integration/flutter_contract.py
```

The main gate runs the last one too, through `tools/dev/rust-gate server-run`.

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

The reader uses the same origin and server path prefix as its web host. The build stages a separate web shell, excludes the sample jackets and never copies Studio controls. The server checks the reader marker and the local CanvasKit distribution before startup.

The browser test signs into the same synthetic account twice. It opens a generated book in page mode, switches to paused focus, plays, saves and resolves a stale checkpoint. One browser marks a page and the other opens and removes the bookmark. Both reload the saved place with independent Focus speeds. The browser accessibility test edits a flashcard answer, verifies the second browser receives the change with the original question, then signs out. It rejects external requests and AI mutations. The UI tests cover all twelve layout presets. A simulated viewport does not test a physical remote, keyboard, microphone or native auth callback.

### Browser installation identity

Both web builds consume the unchanged [install manifest and launcher icons](../../design/brand/web). Keep the relative ID, scope and launch URL so installations under a server prefix reopen at the reader. Only the six approved PNGs and manifest enter the offline icon list.

Run `node --test tests/integration/app_assets.test.mjs` and `python3 tests/integration/flutter_install.py` after building the reader and disposable server. Chromium, WebKit and Firefox check the relative launch identity, image sizes, exact served files and offline response bytes. A physical Home Screen install remains a separate device check.

### The web app on a Home Screen

Saved to a Home Screen, the reader has no browser controls. `web_reader/index.html` asks for this with `viewport-fit=cover` and the web app tags. Don't pad the page or paint a band there: Flutter reads the safe areas from the browser as `viewPadding`, and each page places its own controls. Leave zooming on.

**iOS holds back part of the screen.** An upright Home Screen app is told it has 812 of the 874 points, whichever status bar style it asks for. Sideways it gets all of them. Measured on iOS 27.2 and 26.5 simulators with a 402 by 874 point screen on December 24, 2026.

| `apple-mobile-web-app-status-bar-style` | Where the 62 points go | Can the page use them? |
| --- | --- | --- |
| `black-translucent` | Below the page | Yes, once the document is as tall as the screen. WordPerch uses this. |
| `default`, or no tag | Behind the clock | No. iOS fills them with the colour the page had when it opened, and keeps it until the phone is turned. |

`index.html` therefore makes the document as tall as the screen (`html.tall`) and reports that height as the root element's `clientHeight`, which is where Flutter reads it on iOS. It does this only in an upright iOS Home Screen app that is short by no more than the clock's height. Anything else keeps the height it was given. A cold start reports the whole screen for a moment before iOS takes the 62 points back, so the page checks again on every resize. Drawing past a shorter document isn't enough: iOS cuts the picture off at 812 points and ignores touches below it. WebKit tracks the lost height as [bug 313800](https://bugs.webkit.org/show_bug.cgi?id=313800).

**The blur behind the clock.** iOS 27.2 blurs the top of the page itself, and 26.5 doesn't. `wordperchBlurs` is true in an installed app from 27.2 on, and `ClearTop` then leaves its own blur out and keeps its fade. iOS lays its blur over the whole page, down to 98 points, so `BelowSystemBlur` starts the content 16 points lower there and titles stay sharp. No web API reports the blur, so the page goes by the iOS version. Versions between the two are untested and keep ours. On the web the blur is drawn from a picture of the strip behind it (`lib/ui/backdrop_strip.dart`). A browser that can't do that gets the fade alone, which hides 95% of the page behind the clock (`ClearTop.canBlur`, `TopVeil.alone`). While reading, the iPhone app hides the clock with the controls. A web page can't, so there the fade stays (`PhoneClock.canHide`).

**Icons people already have.** iOS keeps the style an icon was added with. An older icon keeps its bar and its 812 points and goes on working, so nobody has to add it again. Only a new icon fills the screen. WordPerch must not tell people to add the icon again: deleting it deletes what the app stored on the phone. That is downloaded books, drafts, changes not yet sent to the server, settings of this phone, and a sign-in made in the app. A new icon starts with a copy of Safari's cookies, so only someone signed in to WordPerch in Safari stays signed in.

**The colour behind the clock.** `PageEdge` reads the colour of the page's own surface where it meets the bar, `Shades` adds the dimming of an open sheet, and `wordperchPage` gives the result to the document and to `theme-color`. This happens only in an installed app. An ordinary tab keeps its colour.

**Turning the phone.** On iOS 27.2, turning an installed app sideways and back leaves the page scrolled by 62 points, although nothing scrolls. iOS 26.5 doesn't do this. `index.html` scrolls back to the top, except while the keyboard or zooming makes the visible part shorter.

Run `python3 tests/integration/flutter_home_screen.py` for the safe areas, the opening and recovery pages and the colour above each page in Chromium. The height iOS gives the page, its keyboard and turning the phone need a simulator or an iPhone.

### Browser startup and updates

Build the Flutter reader and run `python3 tests/integration/flutter_startup.py` to measure the signed-in Home control, the click into Page and resource transfer in fresh and reused browser contexts. The service worker is disabled for these samples to isolate the HTTP cache. Use `--engine firefox` or `--engine webkit` for the other engines. These loopback timings include browser automation overhead. They do not measure device frame times.

On Linux, `python3 tests/integration/flutter_motion.py --sizes phone tablet web --runs 3` measures scrolling through 61 synthetic titles (`--books` makes a larger library), opening Details and Page, starting and pausing Focus, opening the editor, typing, resizing and saving. The test checks the submitted note after resizing. It needs Chromium and Playwright.

The table shows medians of three runs in Chromium 156 on Linux with software graphics, on a shared build machine. Home measures time until the signed-in Start control appears. Page starts at the click. Transfer counts use the browser resource timing API with service workers blocked. Memory is the largest observed single renderer RSS high-water mark across the interaction sequence.

| Viewport | Cold Home (ms) | Cold Page (ms) | Warm Home (ms) | Warm transfer (bytes) | Renderer (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 402 × 874 | 1,623 | 473 | 1,527 | 25,986 | 313 |
| 1,194 × 834 | 1,677 | 505 | 1,564 | 26,970 | 352 |
| 1,440 × 900 | 1,660 | 542 | 1,573 | 27,626 | 375 |

WebKit and Firefox passed the conditional HTTP checks but reported more warm transfer than Chromium. The motion script reports browser animation callback intervals. At desktop size the median of the run-level 95th percentiles was 50 ms while scrolling and about 17 ms during Focus and typing. The results include automation and scheduling delays. They cannot establish how many frames reached a device display.

The browser release rehearsal creates its own isolated home. It needs Chromium and Playwright WebKit in the same test environment as `flutter_reader.py`.

```sh
tools/dev/flutter-reader
python3 -m unittest discover -s tests/integration -p test_household.py
python3 tests/integration/flutter_shell_update.py
```

The rehearsal uses the real staging functions and an APK placeholder. It stages two web releases, the second with a changed script, then switches the temporary `current` link on a loopback server. Chromium and WebKit each keep one signed-in profile through installation, cached launches, the update and the switch back. The test checks the bytes served after each switch.

The release verifier derives allowed paths from the bundle, checks the entry page and worker against the same release digest and verifies each compressed representation. It refuses preview markers and mixed clients. The disposable household tests cover corrupt packages, unchanged server and device files, the snapshot reference and the rollback target. These checks exercise neither private HTTPS nor a device update.

For Firefox run `python3 tests/integration/flutter_firefox.py` on Linux with Xvfb and software OpenGL. It exercises deep links, history, focus, accessibility preferences and offline EPUB and comic checkpoints headlessly. Firefox 157 passed with the temporary server. It passes without WebGL too: the app then shows the sign-in page's still picture and holds the Notebook's moving light still ([drawn_by_web.dart](../../apps/flutter/lib/data/drawn_by_web.dart)). Playwright only drives the Firefox it was made for, so set `FIREFOX_BIN` to the build that belongs to its version.

Firefox loads the JavaScript build. On NVIDIA under Linux, `web_reader/flutter_bootstrap.js` makes it draw on an antialiased canvas ([#362](https://github.com/StevenBuglione/wordperch/issues/362)). Without it, each copy of the page for blurred glass took about 650 ms there. The setting used about 230 MB more graphics memory at phone size and 380 MB more at 1440 by 900. It isn't used on other graphics: on an Intel chip the copies were already quick, and it slowed the book page from 60 to about 51 frames a second. Firefox on macOS and Windows hasn't been measured. `tests/integration/reader_canvas.test.mjs` checks who gets the setting. `tests/integration/reader_firefox_canvas.py` checks the canvas a built reader draws on, so run it after changing the Flutter version. `tests/integration/reader_firefox.py` measures this in the gate, in the real Firefox on the computer that holds the gate's clone. There, on NVIDIA and with 19 to 34 programs waiting for a processor, a frame of Library took 17 ms. With `--without-fix` it took 667 ms, and the check failed. On a computer with other graphics it can still find a slow page, but not a fault that only NVIDIA has.

### Saved books and offline startup

Details → Keep on this device saves the reading text and chapter markup or all pages of a comic. Scanned PDFs still require the server. When downloads are permitted, saving a reading position also keeps the current text chapter and its successor. Settings → Saved books reports storage, retries pending positions and protects unsent positions on removal. A paired TV keeps no downloads.

The existing `saved.books` index points to `book-<id>` and one-based `page-<id>-<page>` files in Android files, Apple Application Support or browser IndexedDB. Only a last-reader marker matching this server can restore the offline screen. Its disconnected transport cannot submit changes. A confirmed account replays pending positions using the server revision and the order of blocks or pages. A later local move stays queued if an earlier reply arrives. Sign-out never assigns a pending position to a different account.

The reader route answers conditional requests for fixed asset names. The server validates the bytes of the selected representation on revalidation, because a rollback can restore a file with the same size and modification time. The server tests switch both gzip and identity files while holding those values constant. The startup check also requires an empty 304 response from the packaged server for each matching script and renderer request.

The release build writes gzip copies of large files for the server's static route. The worker checks asset integrity on installation. It keeps a versioned list of public shell files under `/reader/`. Each online navigation checks the entry page on the server. Only a matching version and navigation ID allow reuse of the installed files before trying the network. A worker restart or missing ID restores network-first loading. No API results or query values are part of the cache. `flutter_saved.py` switches the entire browser context offline before reloading, turns a page, reconnects and checks the acknowledged position. Run the test on loopback with both Chromium and WebKit. Service worker installation requires a secure context.

### Interrupted edits and study reviews

The browser, Android and iOS use the same `notes.waiting` and `cards.waiting` formats. Queue names include the server path, account type and reader or paired device ID. A card grade contains only the review ID, revision, recall result and operation ID. Failed note submissions retain the words needed to recover the edit. A TV can queue grades and uses the display header. Only reader sessions can replay pending note edits.

Browser tabs share one IndexedDB coordination database, sequence marker and Web Locks. A tab rereads the queue before each mutation, releases the storage lock during HTTP, and acknowledges only the operation it sent. Unreadable queues stay intact. Unassigned changes from older clients require an explicit choice in Settings and a fresh account check. Conflicting versions stay on the device until the reader chooses one. Keeping the local version uses the revision seen during comparison.

Chromium writes local storage to disk late, so a crash can take back the sequence marker while the database keeps its count. The lock tells that apart from a tab that is only behind by the count each page finds when it opens. A crash ends every page. A count that grew after the page opened was therefore written in this run of the browser, and its storage is still on its way: the tab waits up to two seconds of its own waking time, then refuses. A count nobody has touched since the page opened, and that is still missing after two seconds of rereading under the lock, was lost. Only then does the lock go on from the database's count. When the device refuses a save, the reader says so once and asks to stay connected.

What must outlive a crash is therefore kept in that coordination database, beside the count and in the same transaction: unsent notes, cards, places and notebook pages, chat drafts, and the lists of kept books and recordings. [kept_entries.dart](../../apps/flutter/lib/domain/kept_entries.dart) names the entries and holds the rules, and [storage_web.dart](../../apps/flutter/lib/data/offline/storage_web.dart) and `web_reader/offline.js` store them. Page storage gets a copy of each, for the builds before 297, which read nothing else. The books' text stays in its own database. Settings, recent searches and other choices stay in page storage alone.

Going from 297 back to 296 and forward again leaves every unsent note, card, place, notebook page and draft where both builds find it: 296 reads and sends the copies in page storage, and what it leaves unsent there moves into the database when 297 opens.

The database has the last word, so a copy that a crash took back is written again. Only an older build that ran in between can know better, and it leaves a trace: it moves the count. The entries are then compared once. Each has the number of the change that wrote it, and page storage has the number of the last change copied to it.

- If page storage had received everything, the older build saw it all. What it left is taken as it is: a note it sent is gone, and one it added is there.
- If a crash had taken copies back before the older build ran, each note, card, place, book and chat is looked at by itself. One the older build never saw stays. One it saw and removed is dropped. One that was sent or deleted here, and stood only in the old copy, doesn't come back. The last 200 removals of each entry are remembered for this.
- A single value, such as the text of one unsent notebook page, can't be joined. The one in the database stays.

Where the browser refuses the database, as some private windows do, changes are kept in page storage alone, as before, and move over when it opens again. A database that doesn't answer within three seconds counts as refused, so a note is still saved. The database of the kept texts has the same limit: the book then opens from the server.

Run `python3 tests/integration/queue_visibility.py` after assembling this revision of the release reader. It stresses two tabs under Web Locks, IndexedDB alone, a combination of both and an insecure test origin. It checks that closing the lock holder releases its turn, a different browser context sees no data and a stale sequence cannot overwrite newer work. It freezes a tab, saves in another and wakes the first one late. It also kills the browser three times after unsaved storage and checks that two tabs of the next start can save. The counter is synthetic. Run again with `--engine webkit` and `--engine firefox`; the crash part leaves Firefox out.

`flutter_queues.py` interrupts a grade, checks the saved fields, reloads and checks the server acknowledgement. It then interrupts a note and changes it in a second session. The test compares both versions and checks the revision on the conditional write. Run it against disposable data only. Downloads and offline book positions need separate checks.

`flutter_study_apart.py` covers saved study when the connection, the tab or the browser's storage goes. It serves a made-up library over HTTPS under `/private`, in Chromium and WebKit, and needs OpenSSL. It checks that:

- a saved explanation and its passage open without a connection, and the reading place stays
- a tab the browser dropped offline comes back to a page that says so, with the kept books and **Try again**. The Notebook itself needs the server after a reload
- a card answered in a lost tab is sent once, although two tabs come back, and a second profile's later answer doesn't count again
- a kept book opens from the server when a database of the browser never answers
- with site data blocked, the reader opens and says that a review wasn't kept. Without a database it is kept in page storage, and with no room there it is kept in the database
- the next person in the same browser sees nothing of the one before, online or offline

`flutter_closed_app.py` kills the browser with the reader open, as a crash does and as iOS does with an app that waits in the background, and starts it again with the same profile. It serves the same made-up library over HTTPS under `/private`, at iPhone size, in Chromium and WebKit. It checks that the reader is still signed in and at the same place, that a book kept just before is still listed and opens without the server, that a page turned without a connection in it is sent afterwards, that a question typed in a chat and not sent is still in its box, and that a note whose saving was cut off is sent once with all its words. It then saves a note as an older build did and checks that the reader takes it over and sends it. After that note is deleted, its unsent copy is put back, as a crash and an older build would, and the note must stay deleted. The kills come one second after the change. Only the first ending is a proper one in Chromium, which needs up to half a minute to write a new sign-in to the disk. WebKit on Linux isn't Safari, so an iPhone still has to be tried ([#6](https://github.com/StevenBuglione/wordperch/issues/6)).

Signing out removes the books kept on the device from the browser's storage at once. A reading place not sent yet waits there, without its book, until that reader returns.

### Typing with a screen reader on

With a screen reader's tree on, each text field is a real input that the browser focuses at once. Flutter 3.50.3 starts to listen a few frames later and then writes the field's old text back. On a busy computer that erased the first letters of about one try in ten at a person's speed in Chromium, up to 0.6 seconds after focus, and about half of what a password manager filled in. In Playwright's WebKit 27.2 it erased them in nearly every try that began at the moment of focus, and in none that began 0.1 seconds later. In Safari on the iPhone simulator, with its own keyboard, 16 of 34 tries lost everything without the script and none of 35 with it. Without the tree Flutter makes the input itself, and nothing was lost.

`web_reader/typing.js` refuses that one write and tells Flutter what the field holds. It watches a single field from focus until Flutter listens, the field loses focus or 3 seconds pass. The typed text can be a password. What is typed goes to its own field and nowhere else. The script remembers only the text from before the focus, in memory, to recognise that write, and drops it when the watch ends. It never stores, logs or sends anything. Writes after Flutter listens always go through, so the app can clear or change a field.

A program can also fill a field and go on to the next one, or press a button, before Flutter listens. Flutter never opens a field that has lost focus, so it would keep its old text. The script then hands the text to the app at once, with the middle of the field, the text from before and whether it is a password field. `takeLeftText` in `lib/ui/left_text.dart` finds the field at that place and fills it as if someone had typed, without moving the focus. It refuses when no field is there, when something covers it, when it can't be edited, when only one of the two hides its text, and when the app has changed its text meanwhile. Filling both sign-in fields in one go lost 8 of 8 usernames in WebKit 27.2 before this ([#366](https://github.com/StevenBuglione/wordperch/issues/366)), and pressing Sign in at once lost both texts every time.

- `python3 tests/integration/typing_handover.py` plays Flutter's part, with no server or built reader. It covers early keys, deleting, clearing on purpose, composing accents and Japanese, leaving a field at once, and moving between fields. `test/left_text_test.dart` covers the app's part.
- `python3 tests/integration/flutter_typing.py` types into the reader's sign-in page with and without the script.
- `flutter_safari.py --typing` fills both sign-in fields in the iPhone simulator's Safari, run like the [Safari launch check](#safari-launch-on-apple-simulators). A script in the page fills them the way a password manager does, after tapping the middle of the screen as VoiceOver does to turn the tree on. It fills both fields before Flutter gets a turn, once with **Sign in** pressed later and once in the same go, and once with a turn between the fields. In Safari on iOS 27.2, on December 26, 2026, none of 60 fields lost its text with the script and all 60 did without it. No real password manager and no VoiceOver took part.

Run both in Chromium and with `--engine webkit` after changing the script and on every Flutter upgrade. `flutter_typing.py` fails when nothing is lost without the script: then remove `typing.js` and both tests. `test_typing_workaround.py` runs in the gate and fails when the pinned Flutter version changes, until the version in `typing.js` says it was tested again.

### Turning the screen while writing

With a screen reader's tree on, Flutter 3.50.3 puts that tree in a new order when the window changes its size. The field in use is moved with it, and a browser takes the focus from an element that is moved. The words stayed, but what was typed next went nowhere. It happened on every turn between 834 by 1194 and 1194 by 834 in Chromium and in Playwright's WebKit. Without the tree nothing is moved.

The second part of `web_reader/typing.js` moves the field with `moveBefore` where the browser has it, which leaves the focus and the caret alone. Safari doesn't have it yet. It also doesn't tell Flutter that the focus is gone, so for 1.5 seconds after a new size the script gives a field that lost the focus to nothing the focus back. A tap, Tab, Escape or Enter ends that.

`python3 tests/integration/flutter_tablet.py` turns the screen while a note is written, in both browsers. `flutter test test/page_resize_focus_test.dart` checks the app's own part, also at the widths of iPad's Split View.

### Reading appearance and bookmarks

Web storage, Android shared preferences and iOS defaults use the same preference names. The native preference bridge allows only known display preferences, note ownership and pending queue keys. Page tone, text scale, typeface, line spacing, margins and justification inherit device defaults until changed for a book. **Make default** promotes those overrides. **Use device defaults** clears them. Other settings remain untouched. The Focus speed, ceiling, grouping, punctuation delay and typeface belong to the device. The reader restores the selected mode for this reader and book. Links into a passage open on the page. Focus and Listen wait for Play.

Android supports the existing opt-in `reader.hyphens` setting in Settings and Page display. The Android paragraph dictionary proposes line endings off the UI thread. Flutter drops suggestions that do not match its measured line breaks, including differences from inline styles or custom fonts. Headings, epigraphs and original text offsets stay intact. Web and Apple retain ordinary line wrapping. Run `flutter test test/hyphenation_test.dart test/paragraph_run_test.dart` for reflow, mapping, stale responses and missing dictionaries.

The device accessibility page uses the `a11y.*` preferences. System motion and text weight preferences still apply. The screen reader can announce either the presence of a highlight or just the words inside the displayed range. Page line and paragraph spacing, first-line indent, margins, letter and word spacing use presets and numeric overrides. Page breaks, scroll positions, copies, highlights and footnote targets map through to the original UTF-16 text. Headings, epigraphs and the opening body paragraph stay flush. Android automatic hyphenation still needs a renderer check. Focus defaults to Inter and 350 words per minute, with steps of 250, 300, 350, 400, 500 and 600. Drag the last 60 logical pixels on the right edge to move between steps.

Bookmarks belong to the signed-in reader. The chapter sheet lists them in edition order and opens the saved UTF-16 position after pagination changes. A paired display uses only its display routes. The disposable server check verifies duplicate adds, retrieval across sessions and deletion.

### Library and discovery

The paginated Library grid retains sorting, filters and scroll when details open. Search uses the existing ranked catalogue endpoint after 250 ms of quiet input, or 350 ms on TV. Matching notes from the reader’s projected Notebook index can arrive later. A result opens its book, note passage, author, series or named X-Ray entry. Intelligence permissions gate people, places and Ask. Only tapping Ask passes the question to chat. The paired display uses the display routes and remote keyboard.

The device stores up to eight successful searches as newline-separated text at `search.recent`. Prefixes collapse into the completed term. The reader check and history write share a storage lock. Changing the stored owner or signing out clears the list. TV search does not record history.

Author and series IDs may be text or JSON numbers. Treat them as opaque on navigation and preserve leading zeroes.

Author pages filter large catalogs locally. The series page uses the server’s reading order, next book and missing volumes. Book actions update a single rating or list flag at a time. Start over requires confirmation and leaves the library provider's own position intact.

A finished book says when it was finished, and its main button is **Read Again**, or **Listen Again** for a recording. It counts as finished from 99 percent, or once it is marked as finished. The button clears the mark and begins a new reading, so the finish day in the statistics, the highlights and the notes stay, and finishing again counts as a second time. Another device that still has a place from the earlier reading can't save it over the new one. It says that the book was started again and offers the new place. See [a new reading](../v2.0/platform/offline.md#a-new-reading). Read Again needs the server.

### Account, activity and notifications

On a phone, the reader's picture opens Settings, where Inbox, Reading activity and AI activity have their own rows. The account menu on wider screens opens both directly. Inbox never displays the body of a reply waiting for a later chapter. Reading activity groups daily minutes, streaks, totals and each book’s finish dates. The charts use the device’s current UTC offset. Goal edits include the revision on screen. Reload after a conflict before submitting another edit.

Settings opens the server-backed preferences, data counts, AI reading log, administrator feedback, library accounts and device list. Each preference update sends only one choice. The server stores alert routing and reminder choices. Only a reader session offers linking additional libraries, clearing question history and editing goals or finish dates. TV uses the paired display endpoints.

## Connected Notebook

The app loads the reader’s own cursor pages and projects pending edits over them. Search accepts ordinary words and exact tags. Filtering by book uses its ID when available. The reader can pin entries, change the sort order, follow a saved passage, inspect history or open the editor. On a paired display, focus previews the note and Select opens its passage. Only a personal reader can start a new note. The selected book’s checkpoint identifies the paragraph. The editor saves its absolute UTF-16 position and the original quote.

Select notes is available to the individual reader. A paired display cannot run it. `domain/proposal` makes the on-device suggestions and validates each block against the selected notes. A proposal can use local tag counts but cannot link an unselected note. No provider is involved. The reader reviews the selection, its passages, the source of each change and the before/after text. All switches start off. The text view includes the same changes and reasons for rejection.

`data/note_changes.dart` submits only included edits through the existing note operations. Each edit carries the revision shown. The reader resolves concurrent changes against the newer words. A retry keeps the ID of a created note and skips completed steps. Undo restores previous revisions in reverse order and leaves a subsequently edited note alone. This review and retry state lasts only while the page is open.

Practice uses a temporary list. Again puts a prompt at the end. Only the separate due-card review writes grades. Opening a note or changing its pin requests no explanation.

- Check the Notebook with `tests/integration/flutter_notebook.py` and `tests/integration/flutter_notes_tab.py` on the local browser build.
- Run `tests/integration/flutter_notebook.py` on the isolated Flutter distribution to check pin persistence, passage offsets, an exact tag, a single note write, a local proposal, explicit acceptance and undo in Chromium and WebKit.
- Run `tests/integration/flutter_notes_tab.py` on the same distribution for the phone's Notes tab: a new page, a lost connection, an edit from elsewhere, delete, undo and the journal.
- Run `tests/integration/flutter_notebook_whole.py` on the same distribution for a finished book on one page: a novel and a book of ideas, the offer in the journal, an edit by hand, a line's sources and the passage behind it.
- Run `tests/integration/flutter_note_way.py` on the same distribution for how notes are kept: a layout, a rule, trying each on one page, the yes, the undo and a page drawn as questions and cards. It has no AI and puts the model's answer in the database itself.
- Run `test/notebook_workflows_test.dart`, `test/notebook_connected_test.dart` and `test/note_facts_test.dart` for the twelve layouts, AppFlowy and accessible editing, rotation, shortcuts and data rules.
- Run `test/note_proposal_test.dart` and `test/note_proposal_ui_test.dart` for selection, rejection, interruption, conflicts, lost responses and revision-aware undo.

## Code map

- `lib/reader/application.dart` scopes presentation state to a session. The browser keeps the owner cookie separate. A reader’s permissions determine available tabs.
- `lib/reader/workspace.dart` and `library_session.dart` hold the active destinations and scoped image cache. Discovery ignores unread recommendations when choosing a resume hero.
- `reading_session.dart` holds what a page shows. `reading_opening.dart` opens a book at the right place, `reading_chapters.dart` keeps its chapters and which are completed, `chapters_near.dart` fetches a chapter's neighbours and styles, and `saved_reading.dart` saves the place.
- `reading_session.dart`, `page_layout.dart` and `lib/data/reading_journal.dart` separate layout, explicit playback, UTF-16 anchors, minimum reading time and serialized writes. A conflicting save asks which location to keep.
- `annotation_editor.dart` shares `ManuscriptView` with Studio. The server annotation API stores text. Screen readers use a native multiline field for this text. Keep the simulated rich documents confined to the archived Playground.
- `notebook_index.dart` keeps a reader-scoped index of cursor pages, including older results when searching. `note_browser.dart` presents filters. Wide screens keep the preview beside the list. The editor can hide its sidebar. Narrow screens show one selected note and return to the filtered list. The TV can send a passage to the signed-in reader’s drafts.
- `domain/study_entry.dart` preserves existing reflection, recap, explanation and flashcard markers. The editor and history flows keep the note revision. Only the server schedules the next review. Retries of the same grade reuse the same operation. The offline queue holds grades through disconnection.
- `data/notebook.dart` provides draft handoff, history restoration, review, suggestions and placement. The synthetic contract probe verifies a paired TV draft completed on the phone, revision conflicts, stale grades and device revocation. The two editor paths have layout and input tests including the landscape keyboard.
- `ask_controller.dart` uses the server’s conversation service. An unprompted page open requests no generation. Qualification of provider sign-in, model execution, voice and rich answers remains separate.


## Native checks

The default mobile entry point delegates to `lib/native_main.dart`. Studio starts from `lib/studio.dart` on the web. The production builds stage an isolated copy without synthetic jackets. Read the beta version from the repository and set `WORDPERCH_BUILD_NUMBER` explicitly for a planned release. The local test default is 201. These commands build candidates only.

```sh
tools/dev/flutter-native android
tools/dev/flutter-native emulator
tools/dev/flutter-native emulator-release-id
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_native.py phone
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_editor.py phone
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_editor.py tablet
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_focus.py
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_native.py tv
```

The emulator uses the computer's graphics card where the account may use one, and software otherwise. The first line it prints says which. Software drawing in emulator 37.2.12 crashes when the TV app opens a book. A check stops with `EmulatorCrashed` and the signal when the emulator itself ends, so that isn't mistaken for a fault of the app. When a check fails for another reason, the app's threads and Android's own report go to `apps/flutter/build/native/threads.txt` before the emulator is deleted. The check says so when they show [the emulator's freeze](phone-screens.md#when-the-app-freezes).

Complete the server and Flutter web checks above first. Use the repository emulator SDK with API 36 default and TV x86-64 images, a JDK and KVM. The NixOS build uses a separate SDK for Flutter plugins. The Android release candidate is unsigned. The ordinary emulator build has a preview suffix. The `emulator-release-id` build is the debug app under the released application ID, for the phone check only. Use it only on a disposable emulator. It must never be distributed. The phone check seeds Reduce transparency and reading settings before the first launch, signs in to the synthetic server, checks the language choice, alerts, a saved book, Ask, Listen and Focus, and verifies that every setting persists after a restart. The focus check presses Tab on the welcome page of the emulator build and fails if most of the screen changes: Android lays a light highlight over a focused view, and here that view is the whole app, so `MainActivity` turns it off. The TV check uses D-pad input, verifies a saved page with the server and revokes the display.

### Android TV compatibility

Build the separate release with `tools/dev/flutter-native tv-household` at the default test build 201. Use a disposable local TV emulator with the release browser, packaged server and JDK ready.

```sh
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_native.py tv-household
```

The test signs the APK under an ephemeral identity, checks that it is a release package with the released application ID and exercises the app from an empty device. No command uses a paired TV or installs an app for the owner.

On the API 36 x86-64 TV emulator, the release at 65934cf6 passed pairing and revocation, the remote and companion controls, Focus and Listen, search and returning from a highlight. Approval of a real TV update and validation of its installed signing identity are separate from these tests.

### Interrupted Notebook edits

The Android editor checks use disposable API 36 Pixel 6 and Pixel Tablet profiles, a loopback server, synthetic passages and the preview APK. Type two lines across a rotation using both the accessible field and AppFlowy. Verify the displayed paragraphs, stored text and UTF-16 quote length. Reopen the note and replace both paragraphs with Ctrl+A and Backspace. The test uses a virtual USB keyboard because the ADB key combination lost the Ctrl modifier on API 36. The widget test separately forces an active composing word. Disconnect the fixture before saving and check the reader-scoped queue and waiting status. Stop the app, reconnect and verify exactly one revision with unchanged passage anchors. Synthetic screenshots stay in the ignored `apps/flutter/build/native/editor` directory. ADB input and Flutter key events cannot qualify a physical keyboard or a screen reader.

On the web, `tests/integration/flutter_queues.py` also checks the saved edit, sync count and comparison prompt after a competing change. Keep the last loaded entries visible through a temporary connection failure. Reconcile the server copy when the queue shrinks, and clear remote rows on an authorization failure.

### A call in the Android app

`tests/integration/flutter_android_voice.py` starts, mutes, unmutes and ends a voice call in the preview APK of `tools/dev/flutter-native emulator`. The voice service is a stand-in on loopback, so no AI is asked. The microphone hears silence and the emulator plays nothing.

```sh
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_voice.py
ANDROID_ADB_SERVER_PORT=… ANDROID_SERIAL=… python3 tests/integration/flutter_android_voice.py --talkback CONSOLE_PORT
```

The second line uses a running emulator that has TalkBack, and works only by swiping and double-tapping. It installs the app there, and removes it and turns TalkBack off at the end.

### Android release startup

Build `tools/dev/flutter-native android`, then run `tools/dev/lock emulator-phone -- python3 tests/integration/flutter_android_startup.py` with a JDK. This signs a temporary copy with a disposable identity. On a new API 36 emulator the check starts the app with an empty installation, checks the server field, discards the first launch and samples five process cold starts. Each sample reads Android's TotalTime and the process's proportional set size (PSS) three seconds later. It measures the initial Activity draw. Sign-in, usability, real GPU behavior and frame pacing are separate checks. Append `--screens <new-local-directory>` for screenshots from the empty fixture.

Baseline after c9aeb2b3 on the Pixel 6 profile with x86-64 SwiftShader, for 0.1.0 (201):

| First draw median | Slowest | Median PSS | Unsigned APK |
| ---: | ---: | ---: | ---: |
| 783 ms | 816 ms | 86.5 MiB | 79,881,710 bytes |

The universal APK includes 77,886,864 bytes of libraries across ARMv7, ARM64 and x86-64. This is a local artifact size, not a per-device store download. A second run measured 694 ms median, 736 ms slowest and 87.3 MiB median PSS.

### Going back to an older Android app

`tests/integration/flutter_android_going_back.py` installs the earlier code again under a higher build number, over the newer app, as [going back on a phone or TV](../v2.0/DEVICE_SUPPORT.md#go-back-on-a-phone-or-tv) says. It needs four packages, two from each commit, and a JDK:

```bash
WORDPERCH_BUILD_NUMBER=290 tools/dev/flutter-native emulator-profile   # in the earlier checkout; then again with 292
WORDPERCH_BUILD_NUMBER=291 tools/dev/flutter-native emulator-profile   # in the later checkout; then again with 293
python3 tests/integration/flutter_android_going_back.py 290.apk 291.apk 292.apk 293.apk --screens shots
```

Each build writes to the same `reader.apk`, so copy it away before the next one. The server is the later one. The check signs all four with one temporary key, reads without a connection on the newer app and goes back while there still is none. With `--tv` the same packages go onto a TV emulator, which is paired once and steered with the remote's keys.

### One reader on a phone and in a browser

`tests/integration/flutter_two_devices.py` walks one reader through the Android app and Chromium at the same time. It needs `tools/dev/flutter-native emulator-profile`, the web reader and a JDK:

```bash
tools/dev/lock emulator-phone -- python3 tests/integration/flutter_two_devices.py reader.apk
```

The phone goes offline, reads on and changes a note. Meanwhile the browser reads further and changes the same note, and the server restarts. When the phone comes back, nothing newer may be replaced, and the note must ask which version to keep. Then the reader goes back in the book on purpose, and the phone has to follow. A second reader must never see any of it.

### A long reading session

`tests/integration/flutter_long_session.py` reads for about half an hour in the Android app without closing it: 12 rounds of 150 page turns, with a second book in between. It fails if the page isn't the expected one, if the server has another place, if Android ended the app, or if its memory grew by more than 40 MiB. Memory is what Android counts for the whole app in the Library, after both books are closed. Change the length with `--rounds` and `--turns`.

### Architecture-specific Android packages

For a known Android processor, pass its ABI explicitly to `tools/dev/flutter-native android` or `tools/dev/flutter-native tv-household`. Supported values are `armeabi-v7a`, `arm64-v8a` and `x86_64`. With no ABI argument the output remains universal. A single-target build is written separately to `apps/flutter/build/native/<target>/<abi>/reader.apk`. The script checks the compiled engine and app and rejects a package with extra native architectures. This only produces unsigned local artifacts. Keep the established application ID, signing identity and update sequence when comparing releases.

Build `tools/dev/flutter-native android x86_64` in addition to the universal APK and append `--compare-abi` to the startup test for a third measurement on the same emulator. These build 201 packages had the released application ID, Android 26 minimum and Android 36 target. Each contained only the requested architecture. ARM measurements here cover package inspection only.

| Target | ABI | Unsigned APK |
| --- | --- | ---: |
| Android | arm64-v8a | 27,758,349 bytes |
| Android | x86_64 | 29,373,196 bytes |
| TV household | armeabi-v7a | 26,101,535 bytes |
| TV household | x86_64 | 29,373,780 bytes |

On the same API 36 Pixel 6 emulator with five measured cold starts per build, the universal build 201 measured 728 ms median and 766 ms maximum with 86.9 MiB median PSS. The x86-64 build measured 709 ms and 744 ms with 86.9 MiB. The smaller APK cuts local package size by 63%. Both captures showed the same server entry screen.

### Device checks

For an explicitly authorized BRAVIA compatibility check, build with `tools/dev/flutter-native tv-preview` and run `tools/dev/lock bravia -- python3 tests/integration/flutter_bravia.py --verify-install`. This uses the isolated `com.wordperch.app.preview` ID. It requires a connected TV with the installed reader, no existing preview and support for package replacement prevention. It checks the hash, selected ARM ABI and Leanback registration and then removes its own preview. It does not launch the app or verify navigation and playback. If the connection is interrupted, inspect the preview slot before trying again.

For a separately authorized navigation check, add `--verify-navigation` to the install check with a JDK and the disposable server fixture available. The TV must be idle at the launcher. `--wake-idle` explicitly permits waking a sleeping display there. The test starts the preview, enters a loopback address through an ADB reverse tunnel, pairs only to the synthetic library, advances a page, verifies a nonzero position on that server and checks Back. It drops the tunnel on exit. If it woke an idle launcher it restores standby while that launcher remains idle. It stops sending input if another app takes focus. Run `python3 tests/integration/test_flutter_bravia.py` to test these guards without a TV.

The local 0.1.0 (201) ARM debug preview on BRAVIA, Android 12 API 31 with a 1080p logical display, passed launch, pairing, D-pad page turn, persisted progress and Back to Home. The script removed the preview and verified the unchanged installed package path. These results cover ADB key events and Android UI accessibility labels. Physical keypad feel, assistive speech, media interruption and a signed in-place upgrade require separate verification.

For a release-mode check use the same locked BRAVIA command with `--release-preview` and JDK 17. The default build remains the debug preview. The release check builds the TV variant in a temporary export of HEAD, changes only the Android application ID, and signs it with a disposable key. It verifies the ID, version code, non-debuggable package and signature before contacting the device. It uses the same launcher, installed-reader, playback, input, removal and standby checks. Navigation and waking an idle launcher still require the corresponding flags.

The isolated release preview from `5a836cf3` (0.1.0 build 201, armeabi-v7a) on BRAVIA API 31 passed launch, synthetic pairing over ADB reverse, page turn, persisted progress and Back to Home. It returned to standby and removed the temporary installation. Android reported 3,163 ms for a single cold Activity draw after installation. This does not measure time to first interaction. The installed identity was never replaced.

### Apple simulators and builds

For Apple checks use a Mac with Flutter on PATH, CocoaPods, Xcode and an iOS simulator runtime. Start from the project root under the Mac lock. Build signing and distribution are separate decisions.

```sh
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- tools/dev/flutter-native iphone
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- tools/dev/flutter-native simulator
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- python3 tests/integration/flutter_apple.py
```

The first build on a Mac takes about a minute and a half. Later ones reuse what hasn't changed, in every worktree: see [Fast iPhone builds](ios-builds.md). The simulator build contains only this Mac's processor type.

The iPhone build uses no distribution signature. The simulator test creates temporary devices, seeds only synthetic stored preferences and checks requests against a loopback fixture before and after restart. After restore it removes and reinstalls the app on that temporary simulator and checks for any contact with the old fixture over six seconds. It sends a silent notification and checks that the app asks for its Inbox in the background. Vision checks the visible book title and the fresh server entry screen. It removes the devices on exit. The test also seeds a saved book with a pending position in Application Support and verifies that a newer, further server position replaces it without losing text. The packaged server is exercised separately.

The newest installed iOS is used unless `--ios 26.5` names another. Xcode 26.6 can't send a silent notification to an iOS 27.2 simulator ("Notification has no user visible content"), so there the check says that this part was not checked. `verify-ios-alerts` needs iOS 26.5 for a similar reason: the 27.2 simulator refuses every reminder even after Allow.

Interface tests need one more step on that Mac. Xcode 26.6 on macOS 27.3 leaves the test's app stopped (state `T` in `ps`), and the test then waits forever. `kill -CONT` on the `-Runner` app in your own simulator lets it go on, as `verify-ios-alerts` does.

### Local Apple archive rehearsal

The release archive must contain `WordPerch.app/WordPerch` under `Products/Applications`. The regular local Flutter build keeps `Runner.app`. Both paths use the same production entry point, locked dependencies and Swift sources. The staging script excludes sample jackets, local signing files and build output. An archive reuses only downloaded packages and compiled Swift and Objective-C code, and [never anything from a development build](ios-builds.md#releases-stay-separate).

On a development Mac, run this from a trusted checkout with Xcode, CocoaPods and Flutter on PATH. When using a configured remote Mac, send the command with `tools/dev/lock mac -- tools/dev/remote run mac --role ios --` as above. Supply a new empty folder. The rehearsal creates an unsigned device archive and verifies its identity, version, executable, platform and Flutter frameworks. It does not install or upload an app.

```sh
out=$(mktemp -d)
tools/release/flutter-archive 201 "$out" --unsigned
```

If the Mac already has the pinned pub packages, set `WORDPERCH_OFFLINE_BUILD=1` to use them without contacting the registry. The lockfile still applies. Signing stays in the existing release workflow. The device helper retains its signature, entitlement, profile, team and identity checks. Unsigned tests cannot qualify an in-place upgrade.

### Safari launch on Apple simulators

Build the web reader on a machine with the `build` role, then send it to a Mac with Flutter, OpenSSL, Swift and Xcode under the Mac lock. The Mac builds only the iPhone and iPad app. The server binds only to loopback. The test creates a one-day local certificate and trusts its issuer only on the two new simulators. It uses a synthetic setup response, a signed-out reader and the release web files.

```sh
tools/dev/remote run builder --back apps/flutter/build/reader -- tools/dev/flutter-reader
tools/dev/lock mac -- tools/dev/remote run mac --role ios --with apps/flutter/build/reader --back apps/flutter/build/safari-check -- bash -lc 'python3 tests/integration/flutter_safari.py'
```

Safari must reach sign-in from a fresh profile and again at `index.html?launch=2`. On the second launch the server refuses both JavaScript entry points. HTTP responses use `no-store`. Apple Vision checks the visible controls in each screenshot to catch a blank frame after a successful request. Keep the captures in ignored build output. On iOS 26.5 the iPhone 17 Pro and iPad Pro 11-inch M5 simulators both showed the sign-in form in both cases. This passed again after the launch and recovery changes at `27158212`. This check leaves the synthetic API available and does not exercise the private origin or physical hardware.

### Physical iPhone

For a physical iPhone check, use exactly one paired USB phone with the current app installed. After building the unsigned iPhone release on that Mac, run the following with the existing Mac login and local development profile. The default only signs and verifies a temporary copy. It leaves the original build intact.

```sh
tools/dev/lock mac -- tools/dev/lock iphone -- tools/dev/remote run mac --role ios -- python3 tests/integration/flutter_iphone.py --console
```

For an authorized startup check, unlock the phone and append `--verify-launch`. The script requires an empty `com.wordperch.app.preview` slot. It removes URL registrations, checks isolation of the preview keychain group, checks that the process survives startup, removes its temporary installation and compares the original version and build. If the device disconnects, inspect the preview slot before retrying. This check does not establish upgrade, sign-in, playback or interactive parity. It does not enroll devices, register identifiers, export signing keys or upload a build.

### Mobile motion and chapter timing

Mobile reader routes opt out of horizontal parallax at push time because Page can later become Listen. Check that Home stays anchored through drag, cancellation and docking. A parked question can return a frame after the player, so Studio waits for the restore control before sampling. On iOS the tab shader draws to a small disposable image once. This moves first use away from the tap. The lens starts magnifying after the rim lifts. The book and player use tinted glass in motion and restore live backdrop filters at rest.

The Focus countdown caches suffix weights in tenths of a word for the current group size. Each group uses its last word’s pause. Seeking or changing WPM reuses those weights. The countdown estimates whole seconds and includes the current group. The speech engine and timer scheduling can vary.

### Measuring iPhone frame pacing

Use a release build on a ProMotion iPhone. Check that Low Power Mode and Limit Frame Rate are off, and keep the handset cool. From a temporary copy of `apps/flutter` on a development Mac, build the synthetic probe with the pinned SDK.

```sh
flutter pub get --enforce-lockfile
flutter build ios --release --no-pub --no-codesign --target=tool/phone_frames.dart
```

Follow the Mac and iPhone locking rules above. With the owner's approval, sign only a disposable copy using an unused development identifier and its own keychain group. Keep the regular app and Preview installed. The probe scrolls the shared reader over Studio fixtures, opens a book twice, switches tabs and pulls the player into the dock. Copy only `Documents/frames.json` from the disposable container once it finishes, then remove that app. The normal native and browser builds exclude the probe. For a separate control run, add `--dart-define=PREPARE_BYTES=true` to prepare Studio's encoded jackets before the measurement. The reader still has to decode its images. Add `--dart-define=REPORTS=everyday` or `REPORTS=development` to measure with the [device reports](../v2.0/platform/diagnostics.md#what-the-app-does) collecting, and leave it out for the run to compare with.

Reject results with a `failure` field. Report the sample count and the 95th percentile of `buildUs`, `rasterUs` and `totalUs` per action. Compare build and raster separately with 8,333 µs at 120 Hz. `totalUs` includes the pipeline and can span multiple refreshes. For `vsyncUs`, count intervals longer than 12,500 µs and compute cadence as 1,000,000 divided by the mean interval. Exclude idle time between actions. The pull uses consecutive manually requested frames followed by an animated release. Flutter timings describe the app's scheduling and work. Use Instruments to check actual presentation. The system varies the display rate and a synthetic book cannot represent every library or network.

### Session storage

The native host keeps the session cookie in protected storage bound to the server origin. A fresh iOS install uses its own Keychain namespace. The standard release requires HTTPS. The `tv-household` release allows HTTP only to `127.0.0.1` or `localhost`, with no subdomains, and only on Leanback displays, for the household TV's port forward. A phone, a background refresh or a stored address cannot enable this exception. Debug builds use their own development policy.

Run `tools/dev/flutter-native tv-household` for the separate unsigned TV build. It uses the released application ID. Do not distribute the TV build publicly. The normal Android release remains `tools/dev/flutter-native android`. Neither command signs, installs or changes a running device.

Keep native plugin dependencies under review. The AppFlowy dependency tree includes a keyboard plugin that still requires CocoaPods. Neither native host contains a second reader UI.
