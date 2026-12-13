# Surface guides

> V1 reference for migration. For the current Compose apps and web checks, see [WordPerch 2.0](README.md#wordperch-20).

## Browser, Home Screen and standalone iPhone

1. For development, run `npm run dev -- --host 127.0.0.1` and open [the phone preview](http://127.0.0.1:5173/?phone=1). To test an installed web reader, build with `npm run build`, set `FLOWREAD_WEB_ROOT` to the service-readable `dist` directory, and use the gateway's HTTPS `/wordperch/reader/` page. In Safari use **Share → Add to Home Screen**. A fresh browser profile isolates tests without erasing downloads in your usual profile.
2. On first launch choose **EPUB files**, **Kavita**, or **calibre**. Use the import action to open a text EPUB. For a remote library, the gateway supplies the catalog. Set the connection in Settings. A shared Even release preconfigures one HTTPS destination and only exposes the applicable access option. A normal standalone build can accept an address and optional access key.
3. Open a book. Swipe or tap a page edge to move pages. Tap the center or page indicator to reveal reader controls. Open Contents to jump, adjust the page size, or open Word mode and the sliders to adjust speed. Page view and Word mode use the same position. The phone can display the current word in context when following an active glasses session through the gateway.
4. Open **Notebook** for saved notes and sources or use the pencil to capture a thought. For a new quiz, open **Chapter quiz** and choose the provider's model and difficulty. A cached quiz can reopen offline at its saved location. Gateway inference, history retrieval and other network actions require a live connection.
5. For a native build on a configured development Mac, run `npm run build:ios`; then open [the Capacitor project](../../ios/App/App.xcodeproj/project.pbxproj) in Xcode. Use scheme `App`. A simulator build can compile without signing. A physical iPhone needs developer trust, a signing identity, team and provisioned bundle ID. The installed native build has its own sandbox.

Web storage and hosted shell cache have different lifetimes. Imported EPUBs are usually stored in IndexedDB. A service worker update can replace the shell while keeping downloads. If a stale build is suspected, record version, origin and service worker registration before clearing any data.

## Even G2 and R1

**Install.** Use the existing authorized Even beta project or a new project for your own build. Verify the installed reader version in Even Realities before testing. For a remote library, the packaged whitelist must contain the exact HTTPS origin; use the [shared tailnet setup skill](../../.agents/skills/wordperch-tailnet-setup/SKILL.md). Test local EPUB import separately from hosted access.

| Task | Normal path |
| --- | --- |
| Start or resume | Open Wordperch from Even Realities or the configured G2 gesture. It attempts the last book and word, then offers the library when no usable checkpoint is available. |
| Read or pause | Tap R1 to play or pause. The playing display shows one centered word. Pause gives title, chapter, pace and reading estimates. |
| Adjust | Scroll while playing to change speed. While paused, **Quick actions → Reading controls** exposes speed, size and reading brightness. Scroll to preview, tap to keep. The width/position of a styled word must survive pause and resume. |
| Read in Context or Browse Words | From the reader, open the corresponding view and scroll through words or the passage. Choose the position and resume. Long prose should not show implementation markers or clipped lines. |
| Library | Browse Titles, Authors, Genres and downloaded books or choose **Search by voice**. A new download displays transfer state before preparation, local saving and open. A downloaded edition opens offline. |
| Take notes | Choose **Dictate note** for a local recording and later gateway processing, or ask Jeff to draft a thought during a conversation. These paths have different offline behavior. Open Notebook for saved text and its source. |
| Ask Jeff | Configure name, wake phrase and voice in Wordperch settings. Use **Talk to assistant** or supported R1 hold. Speak after the ready indication. Ask about what is read, or give a concrete action such as “Open chapter two of Dune at 350 WPM.” Choose the correct edition when asked. |
| Use the widget | The widget pulls the latest opened edition's cover, chapter and progress from the private gateway. Install its manifest for the correct host. The host refresh interval means a position change may take roughly a minute to reach the panel. The R1 long-press assignment in Even is a separate setting. |

Locked reading and locked voice are separate tests. For the regular Even voice baseline, start with the phone unlocked and AirPods selected. If evaluating the optional native receiver, set **Start locked-phone audio** in the standalone app, then test the actual G2 request with the phone locked. Verify that the receiver and Even request resolve to the same iPhone on the tailnet. A successful visual or accepted render says nothing about sound through the earbuds.

Use [the glasses guide](../glasses-redesign/README.md) for annotated frames. For local verification, run the reader and `npm run simulate` with the official simulator; the command expects port 5173. For fictional visual states open [the design harness](http://127.0.0.1:5173/simulator/glasses/) or add `?native=1` for the official simulator entry. The harness exercises view/controller logic; it does not test Bluetooth, the R1 firmware, iOS scheduling, optical contrast or the AirPods audio route.

## Perch Gateway

This app is a separate SwiftUI host. Follow [its build instructions](../../ios/Gateway/README.md), including `sh ios/Gateway/SDK/prepare-mentra.sh` before building scheme `PerchGate`. The script pins Mentra Bluetooth SDK 3.4.1 and applies the checked-in patch. Use the checked-in script so the same display behavior is available to CI and contributors.

In **Direct Bluetooth**, discover G2 and accept normal iOS pairing prompts. Connect R1 afterward. Use **Tally** to prove input/display first, then open Wordperch. Use **Quick actions → Perch apps** to return to the launcher. The optional Even companion relay is another transport, with its own package and session. Select the path explicitly in reports.

Connection retries and the distinction between *disconnect* and removing a pairing are covered in the Perch guide. Start with the saved reconnect path and the last recorded stage. A factory reset or account unpair wipes useful state and requires the owner's decision. For lock tests, record that the Wordperch reader ran, even if Tally already validated a microphone or echo path.

## Android TV

### Production app on a TV or emulator

Build with JDK 17, Gradle 8.14.x, Android API 36 and build-tools 35.0.0. Follow the [Android TV README](../../android-tv/README.md) for Nix, CA and emulator setup. Select a device from the actual transport list.

```sh
gradle -p android-tv :app:assembleDebug
adb devices -l
adb -s "$TV_SERIAL" install -r android-tv/app/build/outputs/apk/debug/app-debug.apk
adb -s "$TV_SERIAL" shell am start -n com.wordperch.tv/.MainActivity
```

Open **Menu → Settings** to connect the private HTTPS gateway. The TV needs its own working route to that gateway. The USB or TCP ADB link does not provide one. The debug tethered proxy in the Android README is useful for development. Use the normal launcher and direct tailnet connection for independent-TV acceptance.

- **Home** shows the recent reader position and library shelves. Choose **Book details** for Chapters, Notes, Boards and available cast. Use **Browse all** for library sorting.
- **Search** opens with a focused built-in D-pad keyboard. Type or scroll among results for Books, Notes and Boards. A connected keyboard can enter letters and spaces. On Android, selecting the query returns to the app keyboard instead of opening a system overlay. Covers remain full-size after typing. Back from a detail restores the query, filter and selected result.
- **Resume reading** opens the TV single-word reader for an available prepared edition. Use the remote to pause, change speed or size and select chapters. Confirm progress sync against the same edition on the phone before calling it interoperable.
- **Notes** opens captured thoughts and their exact passage. **Boards** opens saved generated visuals for that book where available. A note can be listed under a matched book while retaining a different source edition.
- **Jeff Live** starts on G2. With a book open, say “Talk through this with me on TV” or “Help me make a note on TV.” Keep the Sony app open and available. Use the remote for **Read passage**, **Save note**, **Undo save**, **History**, or **Close**. The G2 and iPhone handle listening and speaking. The TV remote is for navigation, with no TV microphone prerequisite.
- For a recap or character view, use the G2 chapter-end actions or ask Jeff about a named chapter on TV. A real reading-progress boundary is different from seeking manually. An explicit whole-chapter request expands the requested coverage when authorized. Wait for the scene, then verify whether audio and the selected event agree.

### Browser preview

```sh
python3 -m http.server 8246 --bind 127.0.0.1 --directory docs/tv-redesign/pen
```

Open [the sample TV review](http://127.0.0.1:8246/?sample=1). Use arrows, Enter and Escape. Add `?review=1` to reach the scenario picker. To inspect real catalog art, generate the ignored `local-library` snapshot using the [Pen guide](../tv-redesign/pen/README.md). The private browse preview supports routes such as `#Home`, `#Search`, and `#Edition%20<catalog-id>`. `?live=preview` is a scripted Jeff Live scene. Use the Android launcher and authenticated gateway to verify real note writes, dialogs, search persistence, reading progress and inbound G2 actions.
